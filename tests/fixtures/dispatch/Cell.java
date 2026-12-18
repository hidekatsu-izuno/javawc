package dispatch;

public class Cell {
    protected int value;
    private long wide;
    private byte small;
    protected Cell next;

    public Cell withValue(int n) { value = n; return this; }
    public Cell withSmall(byte n) { small = n; return this; }
    public Cell withNext(Cell n) { next = n; return this; }
    public Cell link(long ignored, Cell n, Cell result) { next = n; return result; }
    public long remember(long n) { wide = n; return n; }
    public void set(int n) { value = n; }
    public int get() { return value; }
    public long wide() { return wide; }
    public void wide(long n) { wide = n; }
    public byte small() { return small; }
    public void small(byte n) { small = n; }
    public Cell next() { return next; }
    public void next(Cell n) { next = n; }
    public int mix(int x) { return (value ^ x) * 31; }
    public int low(int x) { return x & 255; }
    public int high(long x) { return (int) (x >>> 32); }
    public int width() { return 8; }

    public interface Format {
        int bits();
        int read(int x);
        int mask(int x);
        int low(int x);
        long scale(long x, int y);
    }
}
