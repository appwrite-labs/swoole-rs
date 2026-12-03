# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,759 | 0.9112× | 0.91× | ✅ |
| json | 22,347 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,502 | 0.8255× | 0.82× | ✅ |
| timer | 206,435 | 329,784 | 0.6260× | 0.63× | ✅ |
| app | 130,615 | 141,722 | 0.9216× | 0.92× | ✅ |
| http2 | 19,945 | 21,365 | 0.9335× | 0.92× | ✅ |
| table | 224,179 | 247,155 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,631 | 0.9074× | 0.9× | ✅ |
| task | 33,138 | 33,570 | 0.9871× | 0.98× | ✅ |
| mysql | 50,924 | 52,385 | 0.9721× | 0.97× | ✅ |
| http-client | 35,582 | 37,710 | 0.9436× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,901 | 109,359 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,046 | 17,835 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 360,720 | 422,453 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,961 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,662 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,335 | 64,816 | 0.5143× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,230 | 21,775 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,318 | 25,378 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,366 | 87,830 | 0.9606× | 0.96× | ✅ |
| dns | 231,153 | 234,421 | 0.9861× | 0.99× | ✅ |
| file | 110,154 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
