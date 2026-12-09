# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d49688e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,041 | 15,796 | 0.8889× | 0.89× | ✅ |
| echo-1k | 17,086 | 18,757 | 0.9109× | 0.91× | ✅ |
| json | 22,279 | 23,633 | 0.9427× | 0.95× | ✅ |
| service-health | 16,632 | 18,355 | 0.9061× | 0.91× | ✅ |
| websocket | 7,017 | 8,506 | 0.8250× | 0.82× | ✅ |
| timer | 206,046 | 328,228 | 0.6278× | 0.63× | ✅ |
| app | 130,424 | 141,528 | 0.9215× | 0.92× | ✅ |
| http2 | 19,942 | 21,350 | 0.9340× | 0.92× | ✅ |
| table | 222,580 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,221 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,001 | 33,418 | 0.9875× | 0.98× | ✅ |
| mysql | 50,754 | 52,078 | 0.9746× | 0.97× | ✅ |
| http-client | 35,599 | 37,712 | 0.9440× | 0.93× | ✅ |
| gzip | 194,462 | 197,424 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,722 | 8,114 | 0.9518× | 0.95× | ✅ |
| connect | 18,590 | 20,593 | 0.9027× | 0.89× | ✅ |
| https | 106,887 | 109,369 | 0.9773× | 0.98× | ✅ |
| wss | 102,132 | 105,253 | 0.9703× | 0.97× | ✅ |
| atomic | 51,142 | 51,703 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,046 | 17,838 | 0.8995× | 0.89× | ✅ |
| http2-concurrent | 360,693 | 422,111 | 0.8545× | 0.85× | ✅ |
| websocket-64k | 84,957 | 160,011 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,416 | 0.6551× | 0.65× | ✅ |
| upload | 417,562 | 1,260,672 | 0.3312× | 0.34× | ✅ |
| static | 33,305 | 64,825 | 0.5138× | 0.52× | ✅ |
| client | 19,035 | 20,468 | 0.9300× | 0.93× | ✅ |
| socket | 20,250 | 21,785 | 0.9295× | 0.93× | ✅ |
| pgsql | 23,283 | 25,376 | 0.9175× | 0.92× | ✅ |
| sqlite | 23,885 | 25,891 | 0.9225× | 0.92× | ✅ |
| curl | 84,401 | 87,851 | 0.9607× | 0.96× | ✅ |
| dns | 231,457 | 234,417 | 0.9874× | 0.99× | ✅ |
| file | 110,149 | 140,301 | 0.7851× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
