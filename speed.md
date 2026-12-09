# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `5d70b8f` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,035 | 15,795 | 0.8885× | 0.89× | ✅ |
| echo-1k | 17,087 | 18,757 | 0.9109× | 0.91× | ✅ |
| json | 22,280 | 23,633 | 0.9427× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 7,017 | 8,502 | 0.8254× | 0.82× | ✅ |
| timer | 206,007 | 327,419 | 0.6292× | 0.63× | ✅ |
| app | 130,393 | 141,503 | 0.9215× | 0.92× | ✅ |
| http2 | 19,943 | 21,355 | 0.9339× | 0.92× | ✅ |
| table | 222,581 | 247,216 | 0.9003× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,002 | 33,418 | 0.9876× | 0.98× | ✅ |
| mysql | 50,767 | 52,078 | 0.9748× | 0.97× | ✅ |
| http-client | 35,596 | 37,713 | 0.9439× | 0.93× | ✅ |
| gzip | 194,463 | 197,424 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,925 | 0.9734× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,722 | 8,114 | 0.9518× | 0.95× | ✅ |
| connect | 18,557 | 20,528 | 0.9040× | 0.89× | ✅ |
| https | 106,865 | 109,319 | 0.9776× | 0.98× | ✅ |
| wss | 102,110 | 105,230 | 0.9703× | 0.97× | ✅ |
| atomic | 51,143 | 51,700 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,024 | 17,793 | 0.9006× | 0.89× | ✅ |
| http2-concurrent | 358,975 | 419,445 | 0.8558× | 0.85× | ✅ |
| websocket-64k | 84,921 | 159,950 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,356 | 17,340 | 0.6549× | 0.65× | ✅ |
| upload | 417,540 | 1,260,597 | 0.3312× | 0.34× | ✅ |
| static | 33,368 | 64,887 | 0.5142× | 0.52× | ✅ |
| client | 19,040 | 20,465 | 0.9304× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,284 | 25,375 | 0.9176× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,450 | 88,031 | 0.9593× | 0.96× | ✅ |
| dns | 231,523 | 234,773 | 0.9862× | 0.99× | ✅ |
| file | 110,136 | 139,669 | 0.7886× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
