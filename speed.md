# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `14e4a72` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,745 | 0.8829× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,703 | 0.9071× | 0.91× | ✅ |
| json | 22,148 | 23,582 | 0.9392× | 0.95× | ✅ |
| service-health | 16,504 | 18,355 | 0.8992× | 0.91× | ✅ |
| websocket | 7,006 | 8,474 | 0.8267× | 0.82× | ✅ |
| timer | 205,894 | 327,360 | 0.6290× | 0.63× | ✅ |
| app | 130,095 | 141,532 | 0.9192× | 0.92× | ✅ |
| http2 | 19,990 | 21,354 | 0.9361× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,520 | 0.9823× | 0.98× | ✅ |
| mysql | 50,716 | 52,296 | 0.9698× | 0.97× | ✅ |
| http-client | 35,544 | 37,707 | 0.9426× | 0.93× | ✅ |
| gzip | 194,678 | 197,661 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,397 | 0.4971× | 0.5× | ✅ |
| udp | 7,734 | 8,137 | 0.9504× | 0.95× | ✅ |
| connect | 18,604 | 20,593 | 0.9034× | 0.89× | ✅ |
| https | 106,750 | 109,371 | 0.9760× | 0.98× | ✅ |
| wss | 102,113 | 105,243 | 0.9703× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,904 | 17,839 | 0.8916× | 0.89× | ✅ |
| http2-concurrent | 359,849 | 422,100 | 0.8525× | 0.85× | ✅ |
| websocket-64k | 84,933 | 160,000 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,335 | 17,408 | 0.6512× | 0.65× | ✅ |
| upload | 417,432 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,261 | 64,767 | 0.5135× | 0.52× | ✅ |
| client | 18,908 | 20,468 | 0.9238× | 0.93× | ✅ |
| socket | 20,112 | 21,774 | 0.9237× | 0.93× | ✅ |
| pgsql | 23,185 | 25,408 | 0.9125× | 0.92× | ✅ |
| sqlite | 23,747 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,152 | 87,876 | 0.9576× | 0.96× | ✅ |
| dns | 231,752 | 234,272 | 0.9892× | 0.99× | ✅ |
| file | 104,102 | 134,262 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8369×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
