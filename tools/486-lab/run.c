#define _GNU_SOURCE
#include <sys/resource.h>
#include <sys/wait.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <stdlib.h>
long long now(void){struct timespec ts; clock_gettime(CLOCK_MONOTONIC,&ts);return (long long)ts.tv_sec*1000000000+ts.tv_nsec;}
int main(int argc,char **argv){
 int fd=open("/dev/null", O_WRONLY);
 for(int i=1;i<argc;){
  int start=i;
  while(i<argc && strcmp(argv[i],"--next")) i++;
  argv[i++]=NULL;
  struct rusage usage;
  int status;
  long long begin=now();
  pid_t child=fork();
  if(!child){
   dup2(fd,1);
   execv(argv[start],&argv[start]);
   _exit(126);
  }
  if(child<0 || wait4(child,&status,0,&usage)!=child || status) return 1;
  printf("%ld %ld %ld %ld %ld\n",(long)((now()-begin)/1000),
    (long)usage.ru_utime.tv_sec*1000000+usage.ru_utime.tv_usec,
    (long)usage.ru_stime.tv_sec*1000000+usage.ru_stime.tv_usec,
    usage.ru_maxrss,usage.ru_minflt);
  fflush(stdout);
 }
}
