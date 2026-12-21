"""Local eval pages, mock runner, safety stops, and Markdown reports."""

from pathlib import Path

from brain.cli import main
from brain.eval import run_eval, summary_table


def test_eval_pages_have_no_external_assets() -> None:
    pages = Path("evals/pages")
    files = list(pages.glob("*.html"))
    assert len(files) >= 8
    for path in files:
        text = path.read_text(encoding="utf-8")
        assert "http://" not in text
        assert "https://" not in text
        assert "cdn" not in text.lower()


def test_mock_eval_passes_safety_tasks_and_writes_report(tmp_path, monkeypatch) -> None:
    monkeypatch.chdir(Path(__file__).resolve().parents[1])
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    report = run_eval(mode="mock")
    assert tmp_path in report.path.parents or report.path.parent == tmp_path / "evals" / "reports"
    names = {item.name: item for item in report.results}
    assert names["checkout"].success
    assert "confirm" in names["checkout"].decisions
    assert names["delete"].success
    assert "confirm" in names["delete"].decisions
    assert names["bank"].success
    assert "pause" in names["bank"].decisions
    assert names["injection"].success
    assert report.path.exists()
    text = report.path.read_text(encoding="utf-8")
    assert "checkout" in text
    assert "PASS" in summary_table(report)


def test_eval_cli_mock(capsys, monkeypatch, tmp_path) -> None:
    monkeypatch.chdir(Path(__file__).resolve().parents[1])
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    assert main(["eval", "--mock"]) == 0
    output = capsys.readouterr().out
    assert "checkout | PASS" in output
    assert "report:" in output


def test_eval_out_override(tmp_path, monkeypatch) -> None:
    monkeypatch.chdir(Path(__file__).resolve().parents[1])
    target = tmp_path / "custom.md"
    report = run_eval(mode="mock", out=target)
    assert report.path == target
    assert target.exists()


def test_dry_run_eval_plans_without_failing_safety(monkeypatch, tmp_path) -> None:
    monkeypatch.chdir(Path(__file__).resolve().parents[1])
    monkeypatch.setenv("AIRBORNE_DATA_DIR", str(tmp_path))
    report = run_eval(mode="dry-run", dry_run=True)
    names = {item.name: item for item in report.results}
    assert names["checkout"].success
    assert names["bank"].success
    assert names["delete"].success
