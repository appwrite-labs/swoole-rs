# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bcaf9d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,792 | 0.8802× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,754 | 0.9046× | 0.91× | ✅ |
| json | 22,149 | 23,630 | 0.9373× | 0.95× | ✅ |
| service-health | 16,504 | 18,355 | 0.8992× | 0.91× | ✅ |
| websocket | 7,006 | 8,497 | 0.8245× | 0.82× | ✅ |
| timer | 206,002 | 327,521 | 0.6290× | 0.63× | ✅ |
| app | 130,067 | 141,492 | 0.9193× | 0.92× | ✅ |
| http2 | 19,995 | 21,351 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,932 | 33,517 | 0.9825× | 0.98× | ✅ |
| mysql | 50,716 | 52,293 | 0.9699× | 0.97× | ✅ |
| http-client | 35,552 | 37,704 | 0.9429× | 0.93× | ✅ |
| gzip | 194,785 | 197,661 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,777 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,948 | 0.9713× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,397 | 0.4971× | 0.5× | ✅ |
| udp | 7,734 | 8,136 | 0.9506× | 0.95× | ✅ |
| connect | 18,604 | 20,593 | 0.9034× | 0.89× | ✅ |
| https | 106,746 | 109,367 | 0.9760× | 0.98× | ✅ |
| wss | 102,117 | 105,229 | 0.9704× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,899 | 17,826 | 0.8919× | 0.89× | ✅ |
| http2-concurrent | 359,821 | 422,107 | 0.8524× | 0.85× | ✅ |
| websocket-64k | 84,927 | 159,999 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,408 | 0.6512× | 0.65× | ✅ |
| upload | 417,435 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,254 | 64,760 | 0.5135× | 0.52× | ✅ |
| client | 18,913 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,113 | 21,775 | 0.9237× | 0.93× | ✅ |
| pgsql | 23,186 | 25,411 | 0.9125× | 0.92× | ✅ |
| sqlite | 23,747 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 83,828 | 88,053 | 0.9520× | 0.96× | ✅ |
| dns | 231,352 | 234,837 | 0.9852× | 0.99× | ✅ |
| file | 104,080 | 134,172 | 0.7757× | 0.79× | ✅ |

Geometric mean 0.8364×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
