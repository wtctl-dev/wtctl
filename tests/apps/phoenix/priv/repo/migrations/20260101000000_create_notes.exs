defmodule Shop.Repo.Migrations.CreateNotes do
  use Ecto.Migration

  def change do
    create table(:notes) do
      add :text, :string, null: false
    end

    create unique_index(:notes, :text)
  end
end
