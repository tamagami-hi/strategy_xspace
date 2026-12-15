import signal

from ssp_worker.child_end import ended_with
from ssp_worker.job_record import Limits

LIMITS = Limits(memory_mib=64)
MOST_LIKELY = (
    "the analysis most likely exceeded its memory limit, SSP_WORKER_MEMORY_MIB=64"
)


def test_a_child_killed_by_signal_11_under_its_address_space_limit_is_named_the_memory_limit():
    said = ended_with(-signal.SIGSEGV, "", LIMITS)
    assert said == (
        f"{MOST_LIKELY}: the child was killed by signal 11 (SIGSEGV) "
        "under that address-space limit"
    )


def test_a_child_that_aborted_under_its_address_space_limit_is_named_the_memory_limit():
    said = ended_with(-signal.SIGABRT, "", LIMITS)
    assert said == (
        f"{MOST_LIKELY}: the child was killed by signal 6 (SIGABRT) "
        "under that address-space limit"
    )


def test_a_child_killed_from_outside_is_not_called_a_memory_end():
    assert ended_with(-signal.SIGKILL, "", LIMITS) == "the child was killed by signal 9"
    assert (
        ended_with(-signal.SIGTERM, "", LIMITS) == "the child was killed by signal 15"
    )


def test_a_memory_error_outside_the_analyses_is_named_without_a_doubt():
    assert ended_with(3, "", LIMITS) == (
        "the analysis exceeded its memory limit, SSP_WORKER_MEMORY_MIB=64"
    )
