"""A hermetic tool to extract information from a provisioning profile.

Provisioning profiles have an embedded plist with information that is used
during the signing process. Apple wraps that plist in a CMS SignedData
container (DER-encoded). This tool extracts the embedded plist with a small
pure-Python DER parser, so it works on Linux and macOS without invoking
`security` or `openssl`.

This script takes one argument, a path to a file containing the JSON
representation of a "control" structure:

  entitlements: If present, a string that denotes the path to write out the
      default entitlements.plist contained in the profile.
  profile_metadata: If present, a string that denotes the path to write out
      some of the metadata from the plist in the profile.
  provisioning_profile: Required. The path to the provisioning profile to
      load from.
  target: Required. The target name, used for warning/error messages.
"""

import json
import plistlib
import sys

UNKNOWN_CONTROL_KEYS_MSG = (
    'Target "%s" used a control structure with unknown key(s): %s'
)

EXTRACT_FROM_PROFILE_FAILED = (
    'While processing target "%s", failed to extract from the provisioning '
    'profile "%s".'
)

# All valid keys in a control structure.
_CONTROL_KEYS = frozenset([
    'entitlements', 'profile_metadata', 'provisioning_profile', 'target',
])

# CMS object identifiers (DER content bytes).
_OID_SIGNED_DATA = bytes.fromhex('2a864886f70d010702')  # 1.2.840.113549.1.7.2
_OID_DATA = bytes.fromhex('2a864886f70d010701')  # 1.2.840.113549.1.7.1


class ProvisioningProfileToolError(RuntimeError):
  """Raised for all errors."""


class _DerNode(object):
  """One DER/BER TLV element."""

  def __init__(self, tag_class, constructed, tag_number, value, content_start, content_end, end):
    self.tag_class = tag_class
    self.constructed = constructed
    self.tag_number = tag_number
    self.value = value
    self.content_start = content_start
    self.content_end = content_end
    self.end = end


def _parse_node(data, offset):
  """Parses one TLV element starting at offset.

  Supports definite lengths and BER indefinite lengths for constructed values.
  """
  if offset < 0 or offset >= len(data):
    raise ValueError("unexpected end of DER input at offset %d" % offset)
  start = offset
  first = data[offset]
  offset += 1
  tag_class = first >> 6
  constructed = bool(first & 0x20)
  tag_number = first & 0x1F
  if tag_number == 0x1F:
    tag_number = 0
    while True:
      if offset >= len(data):
        raise ValueError("truncated high-tag-number at offset %d" % start)
      byte = data[offset]
      offset += 1
      tag_number = (tag_number << 7) | (byte & 0x7F)
      if not (byte & 0x80):
        break
  if offset >= len(data):
    raise ValueError("missing length at offset %d" % start)
  length_byte = data[offset]
  offset += 1
  if length_byte == 0x80:
    if not constructed:
      raise ValueError("indefinite length on primitive element at offset %d" % start)
    content_start = offset
    pos = offset
    while True:
      if pos + 1 >= len(data):
        raise ValueError("unterminated indefinite-length element at offset %d" % start)
      if data[pos] == 0 and data[pos + 1] == 0:
        content_end = pos
        end = pos + 2
        break
      child = _parse_node(data, pos)
      pos = child.end
    return _DerNode(
        tag_class, constructed, tag_number,
        data[content_start:content_end],
        content_start, content_end, end)
  if length_byte & 0x80:
    num_bytes = length_byte & 0x7F
    if num_bytes == 0 or offset + num_bytes > len(data):
      raise ValueError("invalid length at offset %d" % start)
    length = int.from_bytes(data[offset:offset + num_bytes], 'big')
    offset += num_bytes
  else:
    length = length_byte
  content_start = offset
  content_end = content_start + length
  if content_end > len(data):
    raise ValueError("element at offset %d extends past end of input" % start)
  return _DerNode(
      tag_class, constructed, tag_number,
      data[content_start:content_end],
      content_start, content_end, content_end)


def _children(data, node):
  """Parses the children of a constructed node."""
  if not node.constructed:
    raise ValueError("expected a constructed DER element")
  children = []
  pos = node.content_start
  while pos < node.content_end:
    child = _parse_node(data, pos)
    if child.end > node.content_end:
      raise ValueError("child element exceeds parent at offset %d" % pos)
    children.append(child)
    pos = child.end
  if pos != node.content_end:
    raise ValueError("truncated child elements at offset %d" % pos)
  return children


def _decode_oid(content):
  """Decodes a DER OBJECT IDENTIFIER content into a dotted string."""
  if not content:
    raise ValueError("empty OBJECT IDENTIFIER")
  first = content[0]
  if first < 40:
    parts = [0, first]
  elif first < 80:
    parts = [1, first - 40]
  else:
    parts = [2, first - 80]
  if len(content) > 1 and content[-1] & 0x80:
    raise ValueError("unterminated OBJECT IDENTIFIER")
  value = 0
  for byte in content[1:]:
    value = (value << 7) | (byte & 0x7F)
    if not (byte & 0x80):
      parts.append(value)
      value = 0
  return ".".join(str(part) for part in parts)


def _octet_string_bytes(data, node):
  """Returns the bytes of an OCTET STRING, including constructed chunks."""
  if node.tag_class != 0 or node.tag_number != 4:
    raise ValueError(
        "expected OCTET STRING, found class=%d tag=%d" %
        (node.tag_class, node.tag_number))
  if not node.constructed:
    return node.value
  chunks = []
  for child in _children(data, node):
    chunks.append(_octet_string_bytes(data, child))
  return b"".join(chunks)


def extract_embedded_plist(profile_bytes):
  """Extracts the embedded XML plist from a CMS SignedData profile.

  Args:
    profile_bytes: The raw `.mobileprovision` / `.provisionprofile` bytes.
  Returns:
    The embedded plist bytes.
  Raises:
    ValueError: if the CMS structure is malformed or carries no content.
  """
  if profile_bytes.startswith(b'<?xml'):
    return profile_bytes
  # The Clang/Foundation implementation accepts leading whitespace before
  # XML; do the same for hand-written/test profiles.
  stripped = profile_bytes.lstrip(b' \t\r\n')
  if stripped.startswith(b'\xef\xbb\xbf'):
    stripped = stripped[3:].lstrip(b' \t\r\n')
  if stripped.startswith(b'<?xml'):
    return stripped

  outer = _parse_node(profile_bytes, 0)
  if outer.tag_class != 0 or outer.tag_number != 16 or not outer.constructed:
    raise ValueError("profile is not a CMS ContentInfo SEQUENCE")
  outer_children = _children(profile_bytes, outer)
  if len(outer_children) < 2:
    raise ValueError("CMS ContentInfo is missing its content")
  content_type_node = outer_children[0]
  if content_type_node.tag_class != 0 or content_type_node.tag_number != 6:
    raise ValueError("CMS ContentInfo content type is not an OBJECT IDENTIFIER")
  if content_type_node.value != _OID_SIGNED_DATA:
    raise ValueError(
        "unsupported CMS content type %s" % _decode_oid(content_type_node.value))

  explicit_content = outer_children[1]
  if explicit_content.tag_class != 2 or explicit_content.tag_number != 0 or not explicit_content.constructed:
    raise ValueError("CMS ContentInfo is missing its [0] SignedData content")
  signed_data_children = _children(profile_bytes, explicit_content)
  if len(signed_data_children) != 1:
    raise ValueError("expected exactly one SignedData SEQUENCE")
  signed_data = signed_data_children[0]
  if signed_data.tag_class != 0 or signed_data.tag_number != 16 or not signed_data.constructed:
    raise ValueError("CMS SignedData is not a SEQUENCE")
  signed_data_elements = _children(profile_bytes, signed_data)
  # SignedData ::= SEQUENCE { version, digestAlgorithms, encapContentInfo, ... }
  if len(signed_data_elements) < 3:
    raise ValueError("CMS SignedData is too short")
  encap_content_info = signed_data_elements[2]
  if encap_content_info.tag_class != 0 or encap_content_info.tag_number != 16 or not encap_content_info.constructed:
    raise ValueError("CMS encapContentInfo is not a SEQUENCE")
  encap_children = _children(profile_bytes, encap_content_info)
  if len(encap_children) < 2:
    raise ValueError("CMS encapContentInfo has no eContent")
  econtent_type = encap_children[0]
  if econtent_type.tag_class != 0 or econtent_type.tag_number != 6:
    raise ValueError("CMS eContentType is not an OBJECT IDENTIFIER")
  if econtent_type.value not in (_OID_DATA, _OID_SIGNED_DATA):
    raise ValueError(
        "unsupported CMS eContentType %s" % _decode_oid(econtent_type.value))
  econtent = encap_children[1]
  if econtent.tag_class != 2 or econtent.tag_number != 0:
    raise ValueError("CMS eContent is not [0]")
  if econtent.constructed:
    inner = _children(profile_bytes, econtent)
    if len(inner) != 1:
      raise ValueError("CMS eContent [0] must wrap exactly one OCTET STRING")
    return _octet_string_bytes(profile_bytes, inner[0])
  # Some encoders use the implicit form with the OCTET STRING bytes directly.
  return econtent.value


class ProvisioningProfileTool(object):
  """Extracts entitlements and metadata from a provisioning profile."""

  def __init__(self, control):
    self._control = control

  def run(self):
    """Performs the operations requested by the control struct."""
    target = self._control.get('target')
    if not target:
      raise ProvisioningProfileToolError('No target name in control.')

    unknown_keys = set(self._control.keys()) - _CONTROL_KEYS
    if unknown_keys:
      raise ProvisioningProfileToolError(UNKNOWN_CONTROL_KEYS_MSG % (
          target, ', '.join(sorted(unknown_keys))))

    profile_path = self._control.get('provisioning_profile')
    if not profile_path:
      raise ProvisioningProfileToolError('Missing provisioning profile path')

    extracted = self._extract_from_profile(target, profile_path)

    profile_metadata_path = self._control.get('profile_metadata')
    if profile_metadata_path:
      self._write_metadata(profile_metadata_path, extracted)

    entitlements_path = self._control.get('entitlements')
    if entitlements_path:
      self._write_default_entitlements(entitlements_path, extracted)

  @classmethod
  def _extract_from_profile(cls, target, profile_path):
    """Extracts the plist from the provisioning profile."""
    as_str = cls._extract_raw_plist(target, profile_path)
    try:
      return plistlib.loads(as_str)
    except Exception as error:
      raise ProvisioningProfileToolError(
          EXTRACT_FROM_PROFILE_FAILED % (target, profile_path) +
          ' Embedded plist is invalid: %s' % error)

  @classmethod
  def _write_default_entitlements(cls, output_path, provisioning_profile):
    entitlements = provisioning_profile['Entitlements']
    with open(output_path, 'wb') as fp:
      plistlib.dump(entitlements, fp)

  @classmethod
  def _write_metadata(cls, output_path, provisioning_profile):
    # Keep the same explicit subset as rules_apple.
    keys = (
        'AppIDName', 'ApplicationIdentifierPrefix', 'CreationDate', 'Platform',
        'Entitlements', 'ExpirationDate', 'Name', 'TeamIdentifier', 'TeamName',
        'TimeToLive', 'UUID', 'Version',
    )
    output_data = {k: provisioning_profile[k] for k in keys}
    with open(output_path, 'wb') as fp:
      plistlib.dump(output_data, fp)

  @classmethod
  def _extract_raw_plist(cls, target, profile_path):
    """Extracts the raw plist bytes from the provisioning profile."""
    with open(profile_path, mode='rb') as profile_file:
      content = profile_file.read()
    if content.startswith(b'<?xml'):
      return content
    try:
      return extract_embedded_plist(content)
    except Exception as error:
      raise ProvisioningProfileToolError(
          EXTRACT_FROM_PROFILE_FAILED % (target, profile_path) +
          ' %s' % error)


def _main(control_path):
  """Called when running the tool from a shell."""
  with open(control_path) as control_file:
    control = json.load(control_file)

  tool = ProvisioningProfileTool(control)
  try:
    tool.run()
  except ProvisioningProfileToolError as e:
    sys.stderr.write('ERROR: %s\n' % e)
    sys.exit(1)


if __name__ == '__main__':
  if len(sys.argv) != 2:
    sys.stderr.write(
        'ERROR: Path to control file not specified.\n')
    exit(1)

  _main(sys.argv[1])
