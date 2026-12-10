# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `302893e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,038 | 15,792 | 0.8889× | 0.89× | ✅ |
| echo-1k | 17,098 | 18,754 | 0.9117× | 0.91× | ✅ |
| json | 22,282 | 23,630 | 0.9430× | 0.95× | ✅ |
| service-health | 16,640 | 18,351 | 0.9067× | 0.91× | ✅ |
| websocket | 7,005 | 8,506 | 0.8236× | 0.82× | ✅ |
| timer | 206,043 | 327,473 | 0.6292× | 0.63× | ✅ |
| app | 130,458 | 141,550 | 0.9216× | 0.92× | ✅ |
| http2 | 19,968 | 21,348 | 0.9353× | 0.92× | ✅ |
| table | 222,584 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,190 | 101,622 | 0.9072× | 0.9× | ✅ |
| task | 33,059 | 33,418 | 0.9893× | 0.98× | ✅ |
| mysql | 50,846 | 52,078 | 0.9763× | 0.97× | ✅ |
| http-client | 35,587 | 37,709 | 0.9437× | 0.93× | ✅ |
| gzip | 194,495 | 197,420 | 0.9852× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,596 | 0.9921× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,922 | 0.9765× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,365 | 0.4986× | 0.5× | ✅ |
| udp | 7,726 | 8,114 | 0.9522× | 0.95× | ✅ |
| connect | 18,597 | 20,593 | 0.9031× | 0.89× | ✅ |
| https | 106,880 | 109,370 | 0.9772× | 0.98× | ✅ |
| wss | 102,116 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,150 | 51,703 | 0.9893× | 0.98× | ✅ |
| process-mode | 16,035 | 17,832 | 0.8992× | 0.89× | ✅ |
| http2-concurrent | 359,298 | 422,098 | 0.8512× | 0.85× | ✅ |
| websocket-64k | 84,927 | 160,011 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,335 | 17,419 | 0.6507× | 0.65× | ✅ |
| upload | 417,549 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,309 | 64,843 | 0.5137× | 0.52× | ✅ |
| client | 19,039 | 20,468 | 0.9302× | 0.93× | ✅ |
| socket | 20,249 | 21,786 | 0.9295× | 0.93× | ✅ |
| pgsql | 23,324 | 25,409 | 0.9179× | 0.92× | ✅ |
| sqlite | 23,889 | 25,916 | 0.9218× | 0.92× | ✅ |
| curl | 84,483 | 87,876 | 0.9614× | 0.96× | ✅ |
| dns | 231,637 | 235,012 | 0.9856× | 0.99× | ✅ |
| file | 104,321 | 134,337 | 0.7766× | 0.79× | ✅ |

Geometric mean 0.8390×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
