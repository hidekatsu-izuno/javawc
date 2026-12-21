import java.awt.geom.*;
import java.util.NoSuchElementException;

public class FlatteningPathProbe {
    private static class Curves implements PathIterator {
        private final int[] kinds = {SEG_MOVETO, SEG_QUADTO, SEG_CUBICTO, SEG_CLOSE,
                SEG_QUADTO, SEG_LINETO, SEG_MOVETO, SEG_CLOSE};
        private final double[][] points = {
                {2, 1}, {0, 9, 8, 5}, {9, 0, 7, -3, 3, 5}, {},
                {4, 8, 8, 2}, {6, 4}, {3, 9}, {}
        };
        int pos;
        public int getWindingRule() { return WIND_EVEN_ODD; }
        public boolean isDone() { return pos >= kinds.length; }
        public void next() { pos++; }
        public int currentSegment(double[] dst) {
            System.arraycopy(points[pos], 0, dst, 0, points[pos].length);
            return kinds[pos];
        }
        public int currentSegment(float[] dst) { throw new AssertionError(); }
    }

    static void check(double tolerance, int limit) {
        Curves src = new Curves();
        FlatteningPathIterator f = new FlatteningPathIterator(src, tolerance, limit);
        System.out.println(f.getFlatness() + " " + f.getRecursionLimit() + " " + f.getWindingRule());
        PathIterator it = f;
        while (!it.isDone()) {
            double[] d = {-1, -1};
            float[] s = {-2, -2};
            System.out.println(src.pos + " " + it.currentSegment(d) + " " + d[0] + "," + d[1]
                    + " " + it.currentSegment(s) + " " + s[0] + "," + s[1]);
            it.next();
        }
        try {
            it.currentSegment(new double[2]);
            throw new AssertionError();
        } catch (NoSuchElementException expected) {
            System.out.println(expected.getMessage());
        }
    }

    public static void main(String[] args) {
        check(0.125, 0);
        check(0, 3);
        check(0.5, 10);
        check(100, 2);
        for (int i = 0; i < 2; i++) {
            try {
                new FlatteningPathIterator(new Curves(), i == 0 ? -1 : 1, i == 1 ? -1 : 1);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
        }
        Ellipse2D shape = new Ellipse2D.Double(2, 1, 6, 4);
        AffineTransform tx = AffineTransform.getScaleInstance(2, 1);
        FlatteningPathIterator f = new FlatteningPathIterator(shape.getPathIterator(tx), 0.25);
        PathIterator flat = shape.getPathIterator(tx, 0.25);
        System.out.println(f.getRecursionLimit() + " " + (flat instanceof FlatteningPathIterator));
        while (!f.isDone()) {
            double[] a = new double[2], b = new double[2];
            int kind = f.currentSegment(a);
            if (kind != flat.currentSegment(b) || a[0] != b[0] || a[1] != b[1])
                throw new AssertionError();
            System.out.println(kind + " " + a[0] + " " + a[1]);
            flat.next();
            f.next();
        }
        if (!flat.isDone()) throw new AssertionError();
    }
}
