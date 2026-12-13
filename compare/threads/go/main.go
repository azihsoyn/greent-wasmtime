// The Go side of compare/threads, with goroutines and channels:
//
//	spawn N       start a goroutine and wait until it has started; N times
//	hold K        K goroutines blocked at once (run.py reads the peak RSS)
//	pingpong N    N round trips with one goroutine over two unbuffered channels
//	atomics N     the same as pingpong: Go waits on channels, not on a shared flag
//	fib P N T     P goroutines each computing fib(N) T times
//	fib1 N T      the same on this goroutine
package main

import (
	"fmt"
	"os"
	"strconv"
	"sync"
	"time"
)

func fib(n int) int {
	if n < 2 {
		return n
	}
	return fib(n-1) + fib(n-2)
}

func arg(i int) int {
	if len(os.Args) <= i {
		return 0
	}
	n, err := strconv.Atoi(os.Args[i])
	if err != nil {
		panic(err)
	}
	return n
}

func main() {
	mode, n := os.Args[1], arg(2)
	t0 := time.Now()
	us := func(d time.Duration, k int) float64 { return float64(d.Nanoseconds()) / 1000 / float64(k) }
	switch mode {
	case "spawn":
		for i := 0; i < n; i++ {
			ready := make(chan struct{})
			go func() { close(ready) }()
			<-ready
		}
		fmt.Printf("spawn %.3f us each\n", us(time.Since(t0), n))
	case "hold":
		var started sync.WaitGroup
		block := make(chan struct{})
		started.Add(n)
		for i := 0; i < n; i++ {
			go func() { started.Done(); <-block }()
		}
		started.Wait()
		fmt.Printf("hold %d ready in %.1f ms\n", n, float64(time.Since(t0).Microseconds())/1000)
		os.Exit(0)
	case "pingpong", "atomics":
		ping, pong := make(chan int), make(chan int)
		go func() {
			for v := range ping {
				pong <- v
			}
		}()
		t := time.Now()
		for i := 0; i < n; i++ {
			ping <- i
			<-pong
		}
		fmt.Printf("%s %.3f us each\n", mode, us(time.Since(t), n))
	case "fib":
		res := make(chan int)
		for i := 0; i < n; i++ {
			go func() {
				r := 0
				for j := 0; j < arg(4); j++ {
					r += fib(arg(3))
				}
				res <- r
			}()
		}
		for i := 0; i < n; i++ {
			<-res
		}
		fmt.Printf("fib %d workers %d ms\n", n, time.Since(t0).Milliseconds())
	case "fib1":
		r := 0
		for j := 0; j < arg(3); j++ {
			r += fib(n)
		}
		fmt.Printf("fib1 %d ms %v\n", time.Since(t0).Milliseconds(), r > 0)
	default:
		panic("unknown mode " + mode)
	}
}
