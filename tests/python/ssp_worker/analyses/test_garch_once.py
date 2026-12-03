from clustering_views import NONE, view_over

from ssp_worker import volatility
from ssp_worker.analyses import clustering, conditioning


def test_one_job_fits_the_garch_once_for_clustering_and_conditioning(monkeypatch):
    fitted = []
    real = volatility.fit

    def counted(values, split, model):
        fitted.append((model, split))
        return real(values, split, model)

    monkeypatch.setattr("ssp_worker.volatility.fit", counted)
    view = view_over()
    clustering.compute(view, NONE, {})
    garch = [fit for fit in fitted if fit[0] == "garch"]
    conditioning.compute(view, NONE, {})
    assert garch
    assert [fit for fit in fitted if fit[0] == "garch"] == garch


def test_a_forecast_shared_between_analyses_cannot_be_written_to():
    market = clustering.market_of(view_over())
    forecast = volatility.forecast_variance(volatility.market_returns(market), "garch")
    assert not forecast.variance.flags.writeable
    assert not forecast.bounded.flags.writeable
