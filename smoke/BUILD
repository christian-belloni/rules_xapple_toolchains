genrule(
    name = "smoke",
    outs = ["smoke.txt"],
    cmd = "echo BASH=$$BASH_VERSION > $@ && echo HOSTTYPE=$$HOSTTYPE >> $@ && echo MACHTYPE=$$MACHTYPE >> $@ && echo OSTYPE=$$OSTYPE >> $@ && echo '--- /:'; echo /: /* >> $@ && echo '--- /usr/lib:'; echo /usr/lib/* >> $@ && echo '--- /lib:'; echo /lib/* >> $@ && echo '--- /usr/bin:'; echo /usr/bin/* >> $@",
)
