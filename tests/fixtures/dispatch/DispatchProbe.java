import dispatch.Cell;

public class DispatchProbe {
    static int effects;
    static class Signed extends Cell implements Cell.Format {
        public Cell link(long ignored, Cell n, Cell result) { next = n; return this; }
        public Cell withValue(int n) { value = n; return this; }
        public int width() { return 8; }
        public int low(int x) { return x & 255; }
        public int mask(int x) { return x & 255; }
        public long scale(long x, int y) { return x * 17L + y; }
        public int bits() { return 8; }
        public int mix(int x) { return (value ^ x) * 31; }
        public int read(int x) { return (byte) x; }
    }

    static class Unsigned extends Cell implements Cell.Format {
        public Cell link(long ignored, Cell n, Cell result) { next = n; return n; }
        public int width() { return 8; }
        public int low(int x) { return x & 255; }
        public int mask(int x) { return x & 255; }
        public long scale(long x, int y) { return x * 17L + y; }
        public int bits() { return 8; }
        public int read(int x) { return x & 255; }
        public int mix(int x) { return (value ^ x) * 37; }
        public int get() { return super.get() + 1; }
        public Cell withValue(int n) { value = n; return new Cell(); }
        public void set(int n) { super.set(n * 3); }
    }

    static class Observed extends Cell {
        public int mix(int x) { effects++; return (value ^ x) * 31; }
        public synchronized Cell withValue(int n) { effects++; value = n; return this; }
        public synchronized int get() { effects++; return value; }
    }

    static int rhs(int n) { effects++; return n - 1; }

    static int link(Cell current, Cell next, Cell result, int x) {
        try {
            Cell returned = current.link(rhs(x), next, result);
            long value = current.remember(5000000000L * x);
            return (current.next() == next ? 3 : 11) + (current.wide() == value ? 13 : 19)
                    + (returned == result ? 23 : returned == next ? 31 : 37) + (int) (value >>> 32);
        } catch (NullPointerException expected) {
            return 41;
        }
    }

    static int chain(Cell cell, int x) {
        try {
            Cell result = cell.withValue(rhs(x)).withNext(cell).withSmall((byte)x);
            return result.get() + result.small() + (result == cell ? 7 : 13)
                    + (result.next() == cell ? 17 : 23);
        } catch (NullPointerException expected) {
            return 29;
        }
    }

    static int update(Cell cell, int x) {
        cell.set(rhs(x));
        cell.wide((long) x * 5000000000L);
        cell.next(cell);
        cell.small((byte) x);
        return cell.get() + cell.next().get() + cell.width() + cell.small()
                + (int) (cell.wide() >>> 32) + cell.mix(x) + cell.high(cell.wide())
                + cell.low(rhs(x));
    }

    static int decode(Cell.Format format, int x) {
        return format.bits() + format.read(x) + format.mask(x) + format.low(x)
                + (int) (format.scale(5000000000L * x, rhs(x)) >>> 32);
    }

    static class Box {
        int value;
        int read() { return value; }
    }

    static int fields(Box b, int x) {
        b.value = rhs(x) / x;
        return b.value + b.value;
    }

    static int afterCall(Box b) {
        return b.read() + b.value;
    }

    static int ignore(Box unused) { return 41; }

    static int replace(Box b, Box replacement) {
        // The receiver on the operand stack still points to the original box.
        b.value = ignore(b = replacement);
        return b.value;
    }

    static int replaceArray(int[] a, int[] replacement) {
        a[(a = replacement).length - 1] = 23;
        return a[0];
    }

    static int loop(Box b) {
        int n = 0;
        try {
            for (int i = 0; i < 2; i++) {
                n += b.value;
                b = null;
            }
        } catch (NullPointerException expected) {
            return n + 127;
        }
        return n;
    }

    static int caught(Box b) {
        try {
            return b.value;
        } catch (NullPointerException first) {
            try {
                return b.value;
            } catch (NullPointerException second) {
                return 131;
            }
        }
    }

    static int checkedType(Object value) {
        if (!(value instanceof Box)) return 179;
        return ((Box) value).value;
    }

    static int checkedArray(int[] values) {
        int[] copy = java.util.Objects.requireNonNull(values);
        return copy.length + values.length;
    }

    static int guarded(Box box, int[] data, boolean choose) {
        if (box == null || data == null) return 137;
        if (choose) box.value += data.length;
        else data[0] += box.value;
        return box.read() + data[0];
    }

    static int joined(Box first, Box second, int n) {
        if (first == null) return 139;
        Box selected;
        if (n < 0) {
            if (second == null) return 149;
            selected = second;
        } else {
            selected = first;
        }
        return selected.value + (n == 0 ? first : selected).value;
    }

    static int maybeNull(Box box, int n) {
        if (box == null) return 151;
        if (n == 0) box = null;
        try {
            return box.value;
        } catch (NullPointerException expected) {
            return 157;
        }
    }

    static int guardedLoop(Box box, int n) {
        if (box == null) return 163;
        try {
            int result = 0;
            for (int i = 0; i < 3; i++) {
                result += box.value;
                if (n < 0) box = null;
            }
            return result;
        } catch (NullPointerException expected) {
            return 167;
        }
    }

    static int guardEffects(Cell cell, int n) {
        if (cell != null) cell.set(rhs(n));
        try {
            cell.set(rhs(n + 1));
            return cell.get();
        } catch (NullPointerException expected) {
            return 173;
        }
    }

    static int nullChecks(int x) {
        Box box = new Box();
        box.value = x;
        int result = afterCall(box) + box.value + loop(box) + caught(null);
        int[] a = new int[2];
        a[0] = x;
        a[1] = a[0] + a.length;
        result += a[1];
        result += guarded(box, a, x < 0) + guarded(box, null, false) + guarded(null, a, true);
        result += checkedType(box) + checkedType(null) + checkedType(a) + checkedArray(a);
        result += joined(box, new Box(), x) + joined(box, null, x);
        result += maybeNull(box, x) + guardedLoop(box, x);
        result += guardEffects(x == 0 ? null : new Cell(), x);
        try {
            result += fields(null, x);
        } catch (ArithmeticException expected) {
            result += 101;
        } catch (NullPointerException expected) {
            result += 103;
        }
        try {
            result += replace(box, null);
        } catch (NullPointerException expected) {
            result += box.value;
        }
        try {
            result += replaceArray(a, new int[0]);
        } catch (ArrayIndexOutOfBoundsException expected) {
            result += 107;
        }
        Box alias = box;
        if (x < 0) alias = null;
        try {
            result += fields(alias, x);
        } catch (ArithmeticException expected) {
            result += 109;
        } catch (NullPointerException expected) {
            result += 113;
        }
        return result;
    }

    public static int run(int x) {
        effects = 0;
        Signed s = new Signed();
        Unsigned u = new Unsigned();
        int result = update(new Cell(), x) + update(s, x) + update(u, x)
                + update(new Observed(), x) + decode(s, x) + decode(u, x);
        try {
            result += update(null, x);
        } catch (NullPointerException expected) {
            result += 31;
        }
        try {
            result += decode(null, x);
        } catch (NullPointerException expected) {
            result += 79;
        }
        result += chain(s, x) + chain(u, x) + chain(new Observed(), x) + chain(null, x);
        result += link(new Cell(), s, u, x) + link(s, u, null, x)
                + link(u, null, s, x) + link(null, s, u, x);
        return result + nullChecks(x) + 1009 * effects;
    }

    public static void main(String[] args) {
        System.out.println(run(Integer.parseInt(args[0])));
    }
}
