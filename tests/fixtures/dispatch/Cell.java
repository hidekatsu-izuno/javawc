package dispatch;

public class Cell {
    protected int value;
    private long wide;
    private byte small;
    private Cell next;

    public void set(int n) { value = n; }
    public int get() { return value; }
    public long wide() { return wide; }
    public void wide(long n) { wide = n; }
    public byte small() { return small; }
    public void small(byte n) { small = n; }
    public Cell next() { return next; }
    public void next(Cell n) { next = n; }
    public int width() { return 8; }

    public interface Format {
        int bits();
        int read(int x);
    }
}
