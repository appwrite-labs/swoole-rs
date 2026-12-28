# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `4509d85` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,981 | 23,606 | 0.9311× | 0.94× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.89× | ✅ |
| websocket | 6,805 | 8,485 | 0.8020× | 0.81× | ✅ |
| timer | 184,212 | 274,503 | 0.6711× | 0.68× | ✅ |
| app | 128,579 | 139,576 | 0.9212× | 0.92× | ✅ |
| http2 | 19,080 | 21,456 | 0.8893× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,578 | 51,613 | 0.9799× | 0.97× | ✅ |
| http-client | 34,437 | 37,480 | 0.9188× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,397 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,570 | 109,083 | 0.9770× | 0.98× | ✅ |
| wss | 101,921 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,802 | 0.9389× | 0.94× | ✅ |
| http2-concurrent | 359,056 | 426,767 | 0.8413× | 0.85× | ✅ |
| websocket-64k | 84,753 | 159,959 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,854 | 16,771 | 0.6472× | 0.65× | ✅ |
| upload | 416,850 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,575 | 64,718 | 0.5188× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,959 | 21,502 | 0.9282× | 0.93× | ✅ |
| pgsql | 23,110 | 26,651 | 0.8671× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,649 | 87,761 | 0.9531× | 0.96× | ✅ |
| dns | 229,456 | 234,010 | 0.9805× | 0.99× | ✅ |
| file | 103,590 | 129,516 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
