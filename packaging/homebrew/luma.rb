class Luma < Formula
  desc "Local-first computational RAW photography development engine"
  homepage "https://github.com/project-luma/luma"
  version "0.1.0"
  license any_of: ["MIT", "Apache-2.0"]

  # Update url & sha256 when cutting a tagged source release archive
  url "https://github.com/project-luma/luma/archive/refs/tags/v0.1.0.tar.gz"
  sha256 "REPLACE_WITH_SOURCE_TARBALL_SHA256"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/luma-cli")
    generate_completions_from_executable(bin/"luma", "completions")
  end

  test do
    assert_match "Luma Doctor", shell_output("#{bin}/luma doctor")
    assert_match "natural", shell_output("#{bin}/luma presets")
  end
end
