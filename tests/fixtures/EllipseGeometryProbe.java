import java.awt.Shape;
import java.awt.geom.*;
import java.util.Arrays;
import java.util.NoSuchElementException;

public class EllipseGeometryProbe {
    private static void test(Ellipse2D ellipse) {
        Shape shape = ellipse;
        System.out.println(ellipse.getBounds2D().toString() + " " + shape.getBounds().toString()
                + " " + ellipse.isEmpty() + " " + ellipse.hashCode());
        Ellipse2D clone = (Ellipse2D)ellipse.clone();
        if (clone == ellipse || !clone.equals(ellipse) || ellipse.equals(ellipse.getFrame()))
            throw new AssertionError();
        clone.setFrame(3, 4, 5, 6);
        System.out.println(ellipse.equals(clone) + " " + ellipse.getX());
        for (double[] p : new double[][]{{0,0}, {4,2}, {8,2}, {2,3}, {4,4}}) {
            Point2D pt = new Point2D.Double(p[0], p[1]);
            System.out.println(shape.contains(pt) + " " + shape.contains(p[0], p[1]));
        }
        for (double[] r : new double[][]{{0,0,1,1}, {3,1,2,2}, {8,1,1,1}, {4,2,0,0},
                {4,2,-1,-1}, {-1,-1,11,6}, {4,4,2,1}}) {
            Rectangle2D box = new Rectangle2D.Double(r[0],r[1],r[2],r[3]);
            System.out.println(shape.contains(box) + " " + shape.intersects(box)
                    + " " + shape.intersects(r[0],r[1],r[2],r[3]));
        }
        PathIterator iter = shape.getPathIterator(AffineTransform.getTranslateInstance(2, -1));
        System.out.println(iter.getWindingRule());
        while (!iter.isDone()) {
            double[] d = new double[6];
            float[] f = new float[6];
            System.out.println(iter.currentSegment(d) + " " + Arrays.toString(d));
            System.out.println(iter.currentSegment(f) + " " + Arrays.toString(f));
            iter.next();
        }
        try {
            iter.currentSegment(new double[6]);
            throw new AssertionError();
        } catch (NoSuchElementException expected) {}
    }

    public static void main(String[] args) {
        Ellipse2D.Double ellipse = new Ellipse2D.Double(0, 0, 8, 4);
        test(ellipse);
        Ellipse2D.Float small = new Ellipse2D.Float();
        small.setFrame(0f, 0f, 8f, 4f);
        System.out.println(small.equals(ellipse) + " " + (small.hashCode() == ellipse.hashCode()));
        small.x = -1.25f;
        test(small);
        small.setFrame(2.0, 3.0, 0.0, 2.0);
        test(small);
        test(new Ellipse2D.Double(1, 2, -1, 3));
        RectangularShape frame = ellipse;
        PathIterator flat = frame.getPathIterator(null, 0.5);
        while (!flat.isDone()) {
            double[] xy = new double[2];
            System.out.println(flat.currentSegment(xy) + " " + Arrays.toString(xy));
            flat.next();
        }
        try {
            frame.getPathIterator(null, -1.0);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
    }
}
