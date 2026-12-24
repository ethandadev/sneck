"""For lldb. Tells one program that this Mac has four cores and changes nothing else.

WebKit asks the system for hw.physicalcpu_max with sysctlbyname. With CORES=as-is in
the environment of lldb the question is only written down, to compare.
"""

import os
import struct

import lldb


def answer(frame, _location, _extra, _internal):
    process = frame.GetThread().GetProcess()
    problem = lldb.SBError()
    name = process.ReadCStringFromMemory(
        frame.FindRegister("x0").GetValueAsUnsigned(), 64, problem
    )
    if name != "hw.physicalcpu_max":
        return False
    back = frame.FindRegister("lr").GetValueAsUnsigned()
    caller = process.GetTarget().ResolveLoadAddress(back & 0x7FFFFFFFFF)
    print("asked for %s by %s" % (name, caller))
    if os.environ.get("CORES") == "as-is":
        return False
    place = frame.FindRegister("x1").GetValueAsUnsigned()
    process.WriteMemory(place, struct.pack("<i", 4), problem)
    frame.FindRegister("x0").SetValueFromCString("0", problem)
    # Back to the caller, as if the function had run.
    frame.SetPC(back & 0x7FFFFFFFFF)
    print("answered 4 (%s)" % ("done" if problem.Success() else problem))
    return False
