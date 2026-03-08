#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="$ROOT_DIR/data/usage-signals"
HISTORY_DIR="$OUT_DIR/history"
LATEST_FILE="$OUT_DIR/latest.json"

mkdir -p "$HISTORY_DIR"

NOW_UTC="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"
STAMP="$(date -u +"%Y%m%dT%H%M%SZ")"

TMP_DIR="$(mktemp -d /tmp/rv-usage-signals.XXXXXX)"
trap 'rm -rf "$TMP_DIR"' EXIT

STEAM_URL="https://store.steampowered.com/hwsurvey/Steam-Hardware-Software-Survey-Welcome-to-Steam"
DISTROWATCH_POP_URL="https://distrowatch.com/dwres.php?resource=popularity"
DISTROWATCH_DWD_URL="https://distrowatch.com/news/dwd.xml"

STEAM_HTML="$TMP_DIR/steam.html"
DISTROWATCH_HTML="$TMP_DIR/distrowatch-popularity.html"
DISTROWATCH_RSS="$TMP_DIR/distrowatch-latest.xml"

curl -fsSL "$STEAM_URL" -o "$STEAM_HTML"
curl -fsSL "$DISTROWATCH_POP_URL" -o "$DISTROWATCH_HTML"
curl -fsSL "$DISTROWATCH_DWD_URL" -o "$DISTROWATCH_RSS"

STEAM_TSV="$TMP_DIR/steam_metrics.tsv"
: > "$STEAM_TSV"

# Focus on OS-level and Linux distro rows from Steam's OS section.
STEAM_KEYS=(
  "Windows"
  "OSX"
  "Linux"
  "Windows 11 64 bit"
  "Windows 10 64 bit"
  "Arch Linux 64 bit"
  "Linux Mint 22.3 64 bit"
  "Ubuntu Core 24 64 bit"
  "Ubuntu 24.04.3 LTS 64 bit"
)

for key in "${STEAM_KEYS[@]}"; do
  perl -0777 -e '
    use strict;
    use warnings;
    my ($file, $needle) = @ARGV;
    open my $fh, q{<}, $file or die $!;
    local $/;
    my $html = <$fh>;

    if ($html =~ m{<div\s+class="stats_col_mid\s+data_row">\s*<nobr>(?:<strong>)?\Q$needle\E(?:</strong>)?</nobr>\s*</div>\s*<div\s+class="stats_col_right\s+data_row">(?:<strong>)?([0-9.]+)%?(?:</strong>)?</div>\s*<div\s+class="stats_col_right2\s+data_row">(.*?)</div>}si) {
      my $share = $1;
      my $delta_block = $2;
      my $delta = q{};
      if ($delta_block =~ m{([+-]?[0-9.]+)%}s) {
        $delta = $1;
      }
      print "$needle\t$share\t$delta\n";
    }
  ' "$STEAM_HTML" "$key" >> "$STEAM_TSV"
done

DISTROWATCH_TSV="$TMP_DIR/distrowatch_top.tsv"
perl -0777 -e '
  use strict;
  use warnings;
  my ($file) = @ARGV;
  open my $fh, q{<}, $file or die $!;
  local $/;
  my $html = <$fh>;
  my $count = 0;

  while ($html =~ m{<th\s+class="phr1">\s*([0-9]+)\s*</th>\s*<td\s+class="phr2">\s*<a[^>]*href="([^"]+)"[^>]*>([^<]+)</a>\s*</td>\s*<td\s+class="phr3"\s+title="Yesterday:\s*([0-9]+)">\s*([0-9]+)\s*<img[^>]*alt="([^"]+)"}gsi) {
    my ($rank, $slug, $name, $yesterday, $today, $arrow) = ($1, $2, $3, $4, $5, $6);
    my $trend = q{flat};
    if ($arrow =~ m{(?:>|&gt;)}i) {
      $trend = q{up};
    } elsif ($arrow =~ m{(?:<|&lt;)}i) {
      $trend = q{down};
    }
    print join("\t", $rank, $name, $slug, $today, $yesterday, $trend), "\n";
    $count++;
    last if $count >= 25;
  }
' "$DISTROWATCH_HTML" > "$DISTROWATCH_TSV"

DWD_TSV="$TMP_DIR/distrowatch_latest.tsv"
perl -0777 -e '
  use strict;
  use warnings;
  my ($file) = @ARGV;
  open my $fh, q{<}, $file or die $!;
  local $/;
  my $xml = <$fh>;
  my $count = 0;

  while ($xml =~ m{<item>.*?<title>(.*?)</title>.*?<pubDate>(.*?)</pubDate>.*?</item>}gsi) {
    my ($title, $pub) = ($1, $2);
    $title =~ s/\s+/ /g;
    $title =~ s/^\s+|\s+$//g;
    $pub =~ s/\s+/ /g;
    $pub =~ s/^\s+|\s+$//g;
    print "$title\t$pub\n";
    $count++;
    last if $count >= 30;
  }
' "$DISTROWATCH_RSS" > "$DWD_TSV"

STEAM_JSON="$(jq -Rn '[inputs|select(length>0)|split("\t")|{name:.[0],share_pct:(.[1]|tonumber),delta_pct_points:(if (.[2]|length)==0 then null else (.[2]|tonumber) end)}]' < "$STEAM_TSV")"
DISTROWATCH_JSON="$(jq -Rn '[inputs|select(length>0)|split("\t")|{rank:(.[0]|tonumber),name:.[1],slug:.[2],hits_today:(.[3]|tonumber),hits_yesterday:(.[4]|tonumber),trend:.[5],hits_delta:((.[3]|tonumber)- (.[4]|tonumber))}]' < "$DISTROWATCH_TSV")"
DWD_JSON="$(jq -Rn '[inputs|select(length>0)|split("\t")|{title:.[0],published_at:.[1]}]' < "$DWD_TSV")"

jq -n \
  --arg generated_at "$NOW_UTC" \
  --arg steam_url "$STEAM_URL" \
  --arg distrowatch_pop_url "$DISTROWATCH_POP_URL" \
  --arg distrowatch_rss_url "$DISTROWATCH_DWD_URL" \
  --argjson steam "$STEAM_JSON" \
  --argjson distrowatch "$DISTROWATCH_JSON" \
  --argjson distrowatch_latest "$DWD_JSON" \
  '{
    generated_at_utc: $generated_at,
    sources: {
      steam_hardware_survey: $steam_url,
      distrowatch_popularity: $distrowatch_pop_url,
      distrowatch_latest_rss: $distrowatch_rss_url
    },
    steam_os_signals: $steam,
    distrowatch_top_rankings: $distrowatch,
    distrowatch_latest_releases: $distrowatch_latest
  }' > "$LATEST_FILE"

cp "$LATEST_FILE" "$HISTORY_DIR/$STAMP.json"

echo "Wrote usage signals to: $LATEST_FILE"
echo "Wrote history snapshot to: $HISTORY_DIR/$STAMP.json"
