# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bcaf9d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,796 | 0.8803× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,757 | 0.9045× | 0.91× | ✅ |
| json | 22,148 | 23,633 | 0.9372× | 0.95× | ✅ |
| service-health | 16,506 | 18,355 | 0.8993× | 0.91× | ✅ |
| websocket | 7,001 | 8,501 | 0.8236× | 0.82× | ✅ |
| timer | 205,995 | 327,587 | 0.6288× | 0.63× | ✅ |
| app | 130,028 | 141,517 | 0.9188× | 0.92× | ✅ |
| http2 | 20,001 | 21,354 | 0.9366× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,411 | 0.9855× | 0.98× | ✅ |
| mysql | 50,712 | 52,076 | 0.9738× | 0.97× | ✅ |
| http-client | 35,540 | 37,710 | 0.9425× | 0.93× | ✅ |
| gzip | 194,658 | 197,424 | 0.9860× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,596 | 0.9921× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,922 | 0.9765× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,374 | 0.4982× | 0.5× | ✅ |
| udp | 7,730 | 8,114 | 0.9528× | 0.95× | ✅ |
| connect | 18,604 | 20,589 | 0.9036× | 0.89× | ✅ |
| https | 106,746 | 109,367 | 0.9760× | 0.98× | ✅ |
| wss | 102,113 | 105,243 | 0.9703× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,903 | 17,816 | 0.8926× | 0.89× | ✅ |
| http2-concurrent | 359,816 | 422,097 | 0.8524× | 0.85× | ✅ |
| websocket-64k | 84,931 | 160,003 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,408 | 0.6513× | 0.65× | ✅ |
| upload | 417,435 | 1,260,672 | 0.3311× | 0.34× | ✅ |
| static | 33,263 | 64,769 | 0.5136× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,113 | 21,774 | 0.9237× | 0.93× | ✅ |
| pgsql | 23,180 | 25,410 | 0.9122× | 0.92× | ✅ |
| sqlite | 23,746 | 25,901 | 0.9168× | 0.92× | ✅ |
| curl | 84,313 | 88,052 | 0.9575× | 0.96× | ✅ |
| dns | 231,612 | 234,635 | 0.9871× | 0.99× | ✅ |
| file | 104,089 | 134,259 | 0.7753× | 0.79× | ✅ |

Geometric mean 0.8370×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
