package fixture;

public final class ScriptIterator implements java.util.Iterator<String> {
    private int calls;
    private int index;
    public boolean hasNext() {
        calls++;
        return index < 2;
    }
    public String next() {
        if (index >= 2) throw new java.util.NoSuchElementException();
        return index++ == 0 ? "one" : "two";
    }
    public int probes() { return calls; }
}
