# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bcaf9d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,745 | 0.8828× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,706 | 0.9067× | 0.91× | ✅ |
| json | 22,148 | 23,582 | 0.9392× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,474 | 0.8262× | 0.82× | ✅ |
| timer | 205,959 | 327,451 | 0.6290× | 0.63× | ✅ |
| app | 130,134 | 141,502 | 0.9197× | 0.92× | ✅ |
| http2 | 19,994 | 21,350 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,932 | 33,520 | 0.9824× | 0.98× | ✅ |
| mysql | 50,720 | 52,293 | 0.9699× | 0.97× | ✅ |
| http-client | 35,543 | 37,706 | 0.9426× | 0.93× | ✅ |
| gzip | 194,744 | 197,661 | 0.9852× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,397 | 0.4971× | 0.5× | ✅ |
| udp | 7,734 | 8,136 | 0.9506× | 0.95× | ✅ |
| connect | 18,604 | 20,593 | 0.9034× | 0.89× | ✅ |
| https | 106,746 | 109,370 | 0.9760× | 0.98× | ✅ |
| wss | 102,112 | 105,243 | 0.9703× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,904 | 17,835 | 0.8918× | 0.89× | ✅ |
| http2-concurrent | 359,714 | 422,109 | 0.8522× | 0.85× | ✅ |
| websocket-64k | 84,927 | 160,003 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,408 | 0.6513× | 0.65× | ✅ |
| upload | 417,436 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,261 | 64,767 | 0.5135× | 0.52× | ✅ |
| client | 18,913 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,113 | 21,774 | 0.9237× | 0.93× | ✅ |
| pgsql | 23,184 | 25,412 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,312 | 87,972 | 0.9584× | 0.96× | ✅ |
| dns | 231,361 | 234,618 | 0.9861× | 0.99× | ✅ |
| file | 104,085 | 134,259 | 0.7753× | 0.79× | ✅ |

Geometric mean 0.8368×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
