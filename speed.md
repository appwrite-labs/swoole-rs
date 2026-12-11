# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `2fc8cc5` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,793 | 0.8801× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,757 | 0.9045× | 0.91× | ✅ |
| json | 22,149 | 23,633 | 0.9372× | 0.95× | ✅ |
| service-health | 16,504 | 18,355 | 0.8992× | 0.91× | ✅ |
| websocket | 7,005 | 8,497 | 0.8244× | 0.82× | ✅ |
| timer | 206,002 | 327,632 | 0.6288× | 0.63× | ✅ |
| app | 130,081 | 141,534 | 0.9191× | 0.92× | ✅ |
| http2 | 19,995 | 21,351 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,517 | 0.9824× | 0.98× | ✅ |
| mysql | 50,720 | 52,293 | 0.9699× | 0.97× | ✅ |
| http-client | 35,548 | 37,706 | 0.9428× | 0.93× | ✅ |
| gzip | 194,679 | 197,661 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,397 | 0.4971× | 0.5× | ✅ |
| udp | 7,734 | 8,137 | 0.9505× | 0.95× | ✅ |
| connect | 18,604 | 20,589 | 0.9036× | 0.89× | ✅ |
| https | 106,756 | 109,362 | 0.9762× | 0.98× | ✅ |
| wss | 102,118 | 105,243 | 0.9703× | 0.97× | ✅ |
| atomic | 51,017 | 51,700 | 0.9868× | 0.98× | ✅ |
| process-mode | 15,899 | 17,838 | 0.8913× | 0.89× | ✅ |
| http2-concurrent | 359,796 | 422,107 | 0.8524× | 0.85× | ✅ |
| websocket-64k | 84,931 | 159,999 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,408 | 0.6512× | 0.65× | ✅ |
| upload | 417,424 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,330 | 64,836 | 0.5141× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,113 | 21,774 | 0.9237× | 0.93× | ✅ |
| pgsql | 23,183 | 25,412 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,308 | 88,056 | 0.9574× | 0.96× | ✅ |
| dns | 231,011 | 234,626 | 0.9846× | 0.99× | ✅ |
| file | 104,102 | 134,258 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8365×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
