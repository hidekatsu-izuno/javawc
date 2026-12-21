import java.awt.Shape;
import java.awt.geom.*;
import java.util.Arrays;
import java.util.NoSuchElementException;

public final class LineGeometryProbe {
    static void check(Line2D line) {
        Shape shape = line;
        Rectangle2D box = new Rectangle2D.Double(0, 0, 4, 3);
        System.out.println(line.getP1() + " " + line.getP2());
        System.out.println(shape.getBounds2D() + " " + shape.getBounds());
        System.out.println(box.intersectsLine(line) + " " + shape.intersects(box) + " "
                + shape.intersects(0, 0, 4, 3) + " " + shape.contains(line.getP1()));
        for (Point2D p : new Point2D[]{line.getP1(), line.getP2(), new Point2D.Double(-1, 0),
                new Point2D.Float(2, 1), new Point2D.Double(9, 0)}) {
            System.out.println(line.relativeCCW(p) + " " + line.relativeCCW(p.getX(), p.getY())
                    + " " + line.ptLineDist(p) + " " + line.ptSegDist(p)
                    + " " + line.ptSegDistSq(p.getX(), p.getY()) + " "
                    + line.ptLineDistSq(p.getX(), p.getY()));
        }
        Line2D other = new Line2D.Double(1, 1, 2, -1);
        System.out.println(line.intersectsLine(other) + " " + line.intersectsLine(1, 1, 2, -1));
        Line2D copy = (Line2D) line.clone();
        copy.setLine(other);
        if (copy == line || copy.getClass() != line.getClass()) throw new AssertionError();
        AffineTransform tx = AffineTransform.getTranslateInstance(2, -1);
        PathIterator it = shape.getPathIterator(tx, 0.1);
        System.out.println(it.getWindingRule());
        while (!it.isDone()) {
            double[] d = new double[2];
            float[] f = new float[2];
            System.out.println(it.currentSegment(d) + " " + Arrays.toString(d)
                    + " " + it.currentSegment(f) + " " + Arrays.toString(f));
            it.next();
        }
        try {
            it.currentSegment(new double[2]);
            throw new AssertionError();
        } catch (NoSuchElementException ok) {}
    }

    public static void main(String[] args) {
        Line2D.Double d = new Line2D.Double(0, 0, 4, 0);
        check(d);
        d.x1 = 1.25;
        d.y2 = -3.5;
        check(d);
        Line2D.Float f = new Line2D.Float(d.getP2(), d.getP1());
        f.y1 = 2.5f;
        check(f);
        f.setLine(5f, 6f, 5f, 6f);
        check(f);
        d.setLine(new Point2D.Float(3, 2), new Point2D.Double(-3, -2));
        check(d);
        System.out.println(Line2D.linesIntersect(0, 0, 1, 0, 2, 0, 3, 0));
        System.out.println(Line2D.linesIntersect(0, 0, 2, 0, 1, 0, 3, 0));
        System.out.println(Line2D.ptSegDistSq(0, 0, 2, 2, 2, 0));
        System.out.println(Line2D.relativeCCW(0, 0, 2, 2, 3, 3));
    }
}
