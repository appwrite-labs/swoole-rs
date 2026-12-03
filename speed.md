# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `33cf2a7` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,795 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,499 | 0.8258× | 0.82× | ✅ |
| timer | 205,995 | 328,270 | 0.6275× | 0.63× | ✅ |
| app | 130,610 | 141,716 | 0.9216× | 0.92× | ✅ |
| http2 | 19,946 | 21,364 | 0.9336× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,138 | 33,571 | 0.9871× | 0.98× | ✅ |
| mysql | 50,928 | 52,382 | 0.9723× | 0.97× | ✅ |
| http-client | 35,578 | 37,707 | 0.9435× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9513× | 0.95× | ✅ |
| connect | 18,587 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,370 | 0.9774× | 0.98× | ✅ |
| wss | 102,125 | 105,239 | 0.9704× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,051 | 17,816 | 0.9009× | 0.89× | ✅ |
| http2-concurrent | 360,780 | 422,458 | 0.8540× | 0.85× | ✅ |
| websocket-64k | 84,962 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,413 | 0.6550× | 0.65× | ✅ |
| upload | 417,645 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,411 | 64,921 | 0.5146× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,230 | 21,776 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,317 | 25,378 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,884 | 25,929 | 0.9211× | 0.92× | ✅ |
| curl | 84,368 | 87,951 | 0.9593× | 0.96× | ✅ |
| dns | 231,188 | 234,504 | 0.9859× | 0.99× | ✅ |
| file | 110,162 | 139,682 | 0.7887× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
