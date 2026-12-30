defmodule Shop.NoteTest do
  use ExUnit.Case

  alias Ecto.Adapters.SQL.Sandbox
  alias Shop.{Note, Repo}

  # It commits, unlike other tests with Ecto, so that a suite on the same database would see it.
  # It limits the wait itself, and then says what happened.
  @tag timeout: :infinity
  test "nobody else uses the database" do
    mine = System.get_env("SUITE", "alone")

    Sandbox.unboxed_run(Repo, fn ->
      Repo.delete_all(Note)
      Repo.insert!(%Note{text: mine})
      if meeting = System.get_env("MEETING"), do: meet(meeting, mine)
      assert [%Note{text: ^mine}] = Repo.all(Note)
    end)
  end

  # Waits until every other suite has come this far too.
  defp meet(meeting, mine) do
    File.touch!(Path.join(meeting, mine))

    suites = String.to_integer(System.fetch_env!("SUITES"))

    came? = fn _ ->
      Process.sleep(50)
      length(File.ls!(meeting)) == suites
    end

    assert Enum.any?(1..1_200, came?), "another suite did not come"
  end
end
