import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.locks.*;

public class Scale {
  record Report(double worst, int over, double sum) {}
  static final class Clock {
    long last = System.nanoTime(); double worst; int over;
    void tick() { long now = System.nanoTime(); double gap = (now - last) / 1e6; if (gap > worst) worst = gap; if (gap > 1) over++; last = now; }
    Report report(double sum) { return new Report(worst, over, sum); }
  }
  static Report compute(int from, int to, int step) {
    var c = new Clock(); double sum = 0;
    for (int i = from; i < to; i += step) {
      int n = i, k = 0;
      for (int j = 0; j < 2000; j++) { n = n * 1103515245 + 12345; if ((n & 4) != 0) k++; else k ^= n >>> 28; }
      sum += k;
      if ((i & 255) == from) c.tick();
    }
    return c.report(sum);
  }
  static final class Tree { final Tree left, right; Tree(Tree l, Tree r) { left = l; right = r; } }
  static Tree make(int d) { return d == 0 ? new Tree(null, null) : new Tree(make(d - 1), make(d - 1)); }
  static int count(Tree t) { return t.left == null ? 1 : 1 + count(t.left) + count(t.right); }
  static Report trees(int n) { var c = new Clock(); double sum = 0; for (int i = 0; i < n; i++) { sum += count(make(8)); c.tick(); } return c.report(sum); }
  static final class Item { final double id, value; final Item next; Item(double i, double v, Item n) { id = i; value = v; next = n; } }
  static Item list(int n) { Item l = null; for (int j = 0; j < n; j++) l = new Item(j, j, l); return l; }
  static Report live(Item[] kept, int n, int seed) {
    var c = new Clock(); double sum = 0; long at = seed;
    for (int i = 0; i < n; i++) {
      for (int k = 0; k < 100; k++) sum += list(10).value;
      if (i % 10 == 0) { at = (at * 1103 + 12345) % kept.length; kept[(int) at] = list(100); }
      c.tick();
    }
    return c.report(sum);
  }
  static final class Shard { final ReentrantLock lock = new ReentrantLock(); final HashMap<Integer, Double> map = new HashMap<>(); }
  static Report shared(Shard[] shards, int n, int seed) {
    var c = new Clock(); int x = seed;
    for (int i = 0; i < n; i++) {
      x = x * 1103515245 + 12345;
      int key = (x >>> 8) & 0xffff; var s = shards[key & 63];
      s.lock.lock(); try { s.map.merge(key, 1.0, Double::sum); } finally { s.lock.unlock(); }
      if ((i & 255) == 0) c.tick();
    }
    return c.report(n);
  }
  public static void main(String[] a) throws Exception {
    String mode = a[0]; int threads = Integer.parseInt(a[1]), scale = Integer.parseInt(a[2]);
    Item[] kept = new Item[mode.equals("live") ? 20000 : 0]; for (int i = 0; i < kept.length; i++) kept[i] = list(100);
    Shard[] shards = new Shard[64]; for (int i = 0; i < 64; i++) shards[i] = new Shard();
    // Virtual threads, which the JDK's scheduler runs on `threads` carriers, as goroutines and greent's threads.
    long start = System.nanoTime();
    var jobs = new ArrayList<Future<Report>>(); var senders = new ArrayList<Future<?>>();
    var ch = new ArrayBlockingQueue<Item>(256); var end = new Item(0, 0, null);
    double worst = 0, sum = 0; int over = 0;
    try (var pool = Executors.newVirtualThreadPerTaskExecutor()) {
      for (int t0 = 0; t0 < threads; t0++) {
        int t = t0;
        if (mode.equals("pipe")) senders.add(pool.submit(() -> { for (int i = 0; i < 400000 * scale / threads; i++) ch.put(new Item(i, 1, null)); return null; }));
        jobs.add(pool.submit(() -> switch (mode) {
          case "compute" -> compute(t, 256000 * scale, threads);
          case "trees" -> trees(48000 * scale / threads);
          case "live" -> live(kept, 24000 * scale / threads, t + 1);
          case "map" -> shared(shards, 8000000 * scale / threads, t + 1);
          default -> { var c = new Clock(); double s = 0; for (Item m; (m = ch.take()) != end; c.tick()) s += m.value; yield c.report(s); }
        }));
      }
      for (var s : senders) s.get();
      if (mode.equals("pipe")) for (int i = 0; i < threads; i++) ch.put(end);
      for (var j : jobs) { var r = j.get(); worst = Math.max(worst, r.worst); over += r.over; sum += r.sum; }
    }
    System.out.printf("ms %.1f worst %.3f over %d sum %.0f%n", (System.nanoTime() - start) / 1e6, worst, over, sum);
  }
}
