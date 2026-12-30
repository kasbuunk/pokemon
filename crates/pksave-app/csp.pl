#!/usr/bin/env perl
# Trunk post-build hook: gives the built page a Content-Security-Policy.
#
# The policy makes "your save never leaves your device" something the
# browser enforces: the page can only load from and connect to its own
# site, whatever a compromised dependency might try. Trunk starts the app
# from an inline script whose text differs per build, so its hash is
# computed here instead of allowing every inline script.
#
# Release builds only: `trunk serve` injects its own reload script.
use strict;
use warnings;
use Digest::SHA qw(sha256_base64);

exit 0 if ($ENV{TRUNK_PROFILE} // '') ne 'release';
my $path = "$ENV{TRUNK_STAGING_DIR}/index.html";

local $/;
open(my $in, '<:raw', $path) or die "csp: read $path: $!";
my $html = <$in>;
close $in;

my @hashes;
while ($html =~ m{<script([^>]*)>(.*?)</script>}gs) {
    my ($attributes, $script) = ($1, $2);
    next if $attributes =~ /ld\+json/ or $script eq '';
    my $hash = sha256_base64($script);
    $hash .= '=' while length($hash) % 4;
    push @hashes, "'sha256-$hash'";
}
die "csp: no inline start script in $path\n" unless @hashes;

my $policy = join '; ',
    "default-src 'none'",
    "script-src 'self' 'wasm-unsafe-eval' @hashes",
    "connect-src 'self'",
    "img-src 'self' data: https://raw.githubusercontent.com",
    "style-src 'unsafe-inline'",
    "manifest-src 'self'",
    "base-uri 'self'",
    "form-action 'none'";
my $meta = qq{<meta http-equiv="Content-Security-Policy" content="$policy" />};
$html =~ s/<!-- CSP: [^>]*-->/$meta/ or die "csp: no placeholder in $path\n";

open(my $out, '>:raw', $path) or die "csp: write $path: $!";
print $out $html;
close $out or die "csp: write $path: $!";
