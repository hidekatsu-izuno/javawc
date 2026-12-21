import java.awt.geom.AffineTransform;
import java.awt.geom.Area;
import java.awt.geom.Ellipse2D;
import java.awt.geom.Line2D;
import java.awt.geom.PathIterator;
import java.awt.geom.Point2D;
import java.awt.geom.Rectangle2D;

public class AreaProbe {
    private static Area box(double x, double y, double w, double h) {
        return new Area(new Rectangle2D.Double(x, y, w, h));
    }

    private static long scaled(double n) {
        return Math.round(n * 1000000);
    }

    private static void bounds(Rectangle2D r) {
        System.out.println(scaled(r.getX()) + " " + scaled(r.getY()) + " "
                + scaled(r.getWidth()) + " " + scaled(r.getHeight()));
    }

    private static void describe(String name, Area a) {
        System.out.println(name + " " + a.isEmpty() + " " + a.isPolygonal() + " "
                + a.isRectangular() + " " + a.isSingular());
        bounds(a.getBounds2D());
        bounds(a.getBounds());
    }

    private static void query(Area a, double x, double y, double w, double h) {
        Rectangle2D r = new Rectangle2D.Double(x, y, w, h);
        Point2D p = new Point2D.Double(x, y);
        System.out.println(a.contains(p) + " " + a.contains(x, y) + " "
                + a.contains(r) + " " + a.contains(x, y, w, h) + " "
                + a.intersects(r) + " " + a.intersects(x, y, w, h));
    }

    // The two source boxes have an exclusive part each, an overlap, and
    // unoccupied space inside their combined bounding box.
    private static void inspect(String label, Area a) {
        describe(label, a);
        query(a, 1, 1, 1, 1);
        query(a, 5, 3, 1, 1);
        query(a, 9, 7, 1, 1);
        query(a, 1, 7, 1, 1);
        query(a, 3, 1, 2, 2);
        query(a, 0, 0, 12, 8);
        query(a, 12, 8, 1, 1);
        query(a, 5, 3, 0, 1);
        query(a, 5, 3, 1, -1);
    }

    private static void segments(PathIterator it) {
        System.out.println("rule " + it.getWindingRule());
        double[] d = new double[6];
        float[] f = new float[6];
        int count = 0;
        while (!it.isDone()) {
            if (++count > 64) throw new AssertionError("iterator did not advance");
            int type = it.currentSegment(d);
            System.out.println(type + " " + it.currentSegment(f));
            if (type != PathIterator.SEG_CLOSE) {
                System.out.println(scaled(d[0]) + " " + scaled(d[1]) + " "
                        + scaled(f[0]) + " " + scaled(f[1]));
            }
            it.next();
        }
    }

    private static void operations() {
        Area a = box(0, 0, 8, 6);
        Area b = box(4, 2, 8, 6);
        Area union = new Area(a);
        union.add(b);
        inspect("union", union);
        Area difference = new Area(a);
        difference.subtract(b);
        inspect("difference", difference);
        Area overlap = (Area) a.clone();
        overlap.intersect(b);
        inspect("intersection", overlap);
        System.out.println("expected overlap " + overlap.equals(box(4, 2, 4, 4)));
        Area xor = (Area) a.clone();
        xor.exclusiveOr(b);
        inspect("xor", xor);
        union.subtract(overlap);
        System.out.println("same region " + xor.equals(union) + " "
                + xor.equals((Object) union) + " " + xor.equals((Area) null));
        System.out.println("sources " + a.equals(box(0, 0, 8, 6)) + " " + b.equals(box(4, 2, 8, 6)));

        Area touching = box(8, 0, 1, 6);
        touching.intersect(a);
        describe("edge", touching);
        Area separated = new Area(a);
        separated.add(box(10, 0, 1, 1));
        describe("separated", separated);
        query(separated, 9, 0, 0.5, 0.5);
        separated.reset();
        describe("reset", separated);
        separated.add(a);
        System.out.println("restored " + separated.equals(a));
    }

    private static void holes() {
        Area outer = box(0, 0, 10, 10);
        Area inner = box(2, 2, 6, 6);
        outer.subtract(inner);
        describe("hole", outer);
        query(outer, 3, 3, 2, 2);
        query(outer, 1, 1, 8, 8);
        query(outer, 0.25, 4, 1, 1);
        query(outer, 1, 3, 2, 2);
        outer.add(box(4, 4, 2, 2));
        describe("island", outer);
        query(outer, 4.5, 4.5, 1, 1);
        query(outer, 3, 3, 0.5, 0.5);
        outer.add(inner);
        System.out.println("filled " + outer.equals(box(0, 0, 10, 10)) + " " + outer.isRectangular());
    }

    private static void selfOperations() {
        Area a = box(0, 0, 5, 3);
        a.add(a);
        describe("self union", a);
        a.intersect(a);
        describe("self intersection", a);
        Area copy = new Area(a);
        a.subtract(a);
        describe("self difference", a);
        copy.exclusiveOr(copy);
        describe("self xor", copy);
    }

    private static void transforms() {
        Area a = box(-1.25, 1.5, 5.5, 4);
        describe("fractional", a);
        segments(a.getPathIterator(null));
        AffineTransform tx = new AffineTransform(-2, 0, 0, 3, 4, -2);
        segments(a.getPathIterator(tx));
        segments(a.getPathIterator(tx, 0.25));
        Area moved = a.createTransformedArea(tx);
        describe("reflected", moved);
        query(moved, 1, 4, 1, 1);
        describe("original", a);
        a.transform(tx);
        System.out.println("same transform " + a.equals(moved));
        a.transform(new AffineTransform(1, 0.5, 0, 1, 0, 0));
        describe("shear", a);
        query(a, 1, 5, 1, 1);
        a.transform(AffineTransform.getScaleInstance(0, 1));
        describe("collapsed", a);
    }

    public static void main(String[] args) {
        Area empty = new Area();
        describe("empty", empty);
        query(empty, 0, 0, 1, 1);
        segments(empty.getPathIterator(null));
        describe("degenerate", box(1, 2, 0, 3));
        describe("line", new Area(new Line2D.Double(1, 2, 3, 4)));
        operations();
        holes();
        selfOperations();
        transforms();
        Area ellipse = new Area(new Ellipse2D.Double(0, 0, 10, 8));
        describe("ellipse", ellipse);
        query(ellipse, 4, 3, 2, 2);
        query(ellipse, 0, 0, 0.5, 0.5);
        query(ellipse, 0, 0, 3, 3);
        query(ellipse, 10, 3, 1, 1);
        try { ellipse.transform(null); }
        catch (NullPointerException expected) { System.out.println("null transform"); }
        try { ellipse.createTransformedArea(null); }
        catch (NullPointerException expected) { System.out.println("null transformed copy"); }
    }
}
