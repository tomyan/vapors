"""E613 job 12b: run one measured process with transparent huge pages off, then exec it in place.

Sets prctl(PR_SET_THP_DISABLE, 1), reads it back with prctl(PR_GET_THP_DISABLE), prints the attestation line
`E613T pid=<pid> pr_get_thp_disable=<value>` and execs the command in the same process. The flag "is inherited by a
child created via fork(2) and is preserved across execve(2)" (PR_SET_THP_DISABLE(2const)), so the saved job-12
binary runs with it set, under the pid the line names, without a rebuild. Exits 1 without exec if either prctl fails
or the flag does not read back as 1. Usage: thpoff607.py COMMAND [ARG...]"""
import ctypes, os, sys

PR_SET_THP_DISABLE, PR_GET_THP_DISABLE = 41, 42
libc = ctypes.CDLL(None, use_errno=True)
libc.prctl.argtypes = [ctypes.c_int, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_ulong]
if len(sys.argv) < 2:
    sys.exit("usage: thpoff607.py COMMAND [ARG...]")
if libc.prctl(PR_SET_THP_DISABLE, 1, 0, 0, 0) != 0:
    sys.exit(f"refused: prctl(PR_SET_THP_DISABLE, 1) failed: {os.strerror(ctypes.get_errno())}")
value = libc.prctl(PR_GET_THP_DISABLE, 0, 0, 0, 0)
print(f"E613T pid={os.getpid()} pr_get_thp_disable={value}", flush=True)
if value != 1:
    sys.exit(f"refused: PR_GET_THP_DISABLE reads {value}, not 1")
os.execv(sys.argv[1], sys.argv[1:])
