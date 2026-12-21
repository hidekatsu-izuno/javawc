import java.awt.Shape;
import java.awt.geom.*;
import java.util.Arrays;
import java.util.NoSuchElementException;

public final class RoundRectangleProbe {
    static void check(RoundRectangle2D rr) {
        Shape shape = rr;
        System.out.println(shape.getBounds2D() + " " + shape.getBounds() + " "
                + rr.getArcWidth() + " " + rr.getArcHeight() + " " + rr.isEmpty());
        RoundRectangle2D copy = (RoundRectangle2D) rr.clone();
        if (rr == copy || !rr.equals(copy) || rr.equals(rr.getFrame())) throw new AssertionError();
        copy.setFrame(1, 1, 3, 3);
        System.out.println(rr.equals(copy) + " " + rr.hashCode() + " "
                + copy.getArcWidth() + " " + copy.getArcHeight());
        for (double y : new double[]{-1, 0, 0.25, 1, 2, 3, 4}) {
            for (double x : new double[]{-1, 0, 0.25, 1, 2, 4, 7, 8}) {
                Rectangle2D query = new Rectangle2D.Double(x, y, 1, 1);
                System.out.println(shape.contains(x, y) + " " + shape.contains(query)
                        + " " + shape.intersects(query));
            }
        }
        System.out.println(rr.contains(3, 2, 0, 1) + " " + rr.intersects(1, 1, 1, -1));
        PathIterator cursor = shape.getPathIterator(AffineTransform.getTranslateInstance(2, -1));
        System.out.println(cursor.getWindingRule());
        while (!cursor.isDone()) {
            double[] d = new double[6];
            float[] f = new float[6];
            System.out.println(cursor.currentSegment(d) + " " + Arrays.toString(d));
            System.out.println(cursor.currentSegment(f) + " " + Arrays.toString(f));
            cursor.next();
        }
        try {
            cursor.currentSegment(new double[6]);
            throw new AssertionError();
        } catch (NoSuchElementException expected) {
            System.out.println(expected.getMessage());
        }
    }

    public static void main(String[] args) {
        RoundRectangle2D.Double d = new RoundRectangle2D.Double(0, 0, 8, 4, 4, 2);
        check(d);
        RoundRectangle2D.Float f = new RoundRectangle2D.Float();
        f.setRoundRect(d);
        System.out.println(d.equals(f) + " " + (d.hashCode() == f.hashCode()));
        f.arcwidth = -12;
        f.archeight = 7;
        check(f);
        f.setRoundRect(0f, 0f, 8f, 4f, 0f, 0f);
        check(f);
        f.setRoundRect(-0.25, 0.5, 3.5, 2.0, 1.5, 0.5);
        d.setRoundRect(f);
        check(d);
        d.width = -3;
        check(d);
        RoundRectangle2D shape = new RoundRectangle2D.Float(0, 0, 8, 4, 4, 2);
        PathIterator flat = shape.getPathIterator(null, 0.125);
        while (!flat.isDone()) {
            double[] p = new double[2];
            System.out.println(flat.currentSegment(p) + " " + Arrays.toString(p));
            flat.next();
        }
    }
}
