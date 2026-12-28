#include <curl/curl.h>
#include <pthread.h>
#include <stdint.h>

// Use libcurl from the host system, with the system TLS trust store.
typedef int (*Accept)(void *,const unsigned char *,size_t);
typedef struct { Accept accept; void *data; } Receiver;
static size_t receive(char* ptr,size_t size,size_t n,void* context) {
    Receiver* r=context;
    if (size && n>SIZE_MAX/size) return 0;
    return r->accept(r->data,(const unsigned char*)ptr,size*n)?size*n:0;
}
static int progress(void* context,curl_off_t a,curl_off_t b,curl_off_t c,curl_off_t d) {
    (void)a; (void)b; (void)c; (void)d;
    Receiver* r=context;
    return !r->accept(r->data,NULL,0);
}
static pthread_once_t once=PTHREAD_ONCE_INIT;
static int initialized=0;
static void init_curl(void) {initialized=curl_global_init(CURL_GLOBAL_DEFAULT)==CURLE_OK;}
int et_fetch(const char* url, const char* agent, Accept accept, void* data) {
    pthread_once(&once,init_curl);
    if(!initialized)return -1;
    CURL* curl=curl_easy_init();
    if(!curl)return -1;
    Receiver r={accept,data};
    #define SET(o,v) do { if (curl_easy_setopt(curl,o,v)!=CURLE_OK){curl_easy_cleanup(curl);return -2;} }while(0)
    SET(CURLOPT_URL,url);
    SET(CURLOPT_USERAGENT,agent);
    SET(CURLOPT_NOSIGNAL,1L);
    SET(CURLOPT_FOLLOWLOCATION,1L);
    SET(CURLOPT_MAXREDIRS,8L);
    #pragma GCC diagnostic push
    #pragma GCC diagnostic ignored "-Wdeprecated-declarations"
    SET(CURLOPT_PROTOCOLS,(long)CURLPROTO_HTTPS);
    SET(CURLOPT_REDIR_PROTOCOLS,(long)CURLPROTO_HTTPS);
    #pragma GCC diagnostic pop
    SET(CURLOPT_FAILONERROR,1L);
    SET(CURLOPT_CONNECTTIMEOUT,20L);
    SET(CURLOPT_LOW_SPEED_LIMIT,64L);
    SET(CURLOPT_LOW_SPEED_TIME,35L);
    SET(CURLOPT_WRITEFUNCTION,receive);
    SET(CURLOPT_WRITEDATA,&r);
    SET(CURLOPT_XFERINFOFUNCTION,progress);
    SET(CURLOPT_XFERINFODATA,&r);
    SET(CURLOPT_NOPROGRESS,0L);
    #undef SET
    CURLcode code=curl_easy_perform(curl);
    long status=0;
    curl_easy_getinfo(curl,CURLINFO_RESPONSE_CODE,&status);
    curl_easy_cleanup(curl);
    return status>=400?(int)status:code==CURLE_OK?(int)status:-(int)code;
}
