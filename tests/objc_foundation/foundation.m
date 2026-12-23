#import <Foundation/Foundation.h>

// Exercises the Darwin/CoreFoundation/Combine module chain from ObjC.
NSString *timestamp(void) {
  return [NSDateFormatter localizedStringFromDate:[NSDate date]
                                       dateStyle:NSDateFormatterShortStyle
                                       timeStyle:NSDateFormatterShortStyle];
}
