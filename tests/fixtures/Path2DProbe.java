import java.awt.Shape;
import java.awt.geom.AffineTransform;
import java.awt.geom.GeneralPath;
import java.awt.geom.IllegalPathStateException;
import java.awt.geom.Path2D;
import java.awt.geom.PathIterator;
import java.awt.geom.Point2D;
import java.awt.geom.Rectangle2D;

public class Path2DProbe {
    private static long scaled(double n) { return Math.round(n * 1000000); }

    private static void current(Path2D path) {
        Point2D p = path.getCurrentPoint();
        if (p == null) {
            System.out.println("empty");
        } else {
            System.out.println("current " + scaled(p.getX()) + " " + scaled(p.getY()));
        }
    }

    private static void bounds(Rectangle2D b) {
        System.out.println("bounds " + scaled(b.getX()) + " " + scaled(b.getY())
                + " " + scaled(b.getWidth()) + " " + scaled(b.getHeight()));
    }

    private static void segments(PathIterator it) {
        System.out.println("rule " + it.getWindingRule());
        double[] d = new double[6];
        float[] f = new float[6];
        int count = 0;
        while (!it.isDone()) {
            if (++count > 512) throw new AssertionError("iterator did not terminate");
            int type = it.currentSegment(d);
            System.out.println("segment " + type + " " + it.currentSegment(f));
            int size = type == PathIterator.SEG_CLOSE ? 0 :
                    type == PathIterator.SEG_CUBICTO ? 6 :
                    type == PathIterator.SEG_QUADTO ? 4 : 2;
            for (int i = 0; i < size; i++) {
                System.out.println(scaled(d[i]) + " " + scaled(f[i]));
            }
            it.next();
        }
    }

    private static void exercise(Path2D path) {
        System.out.println(path.getWindingRule());
        current(path);
        bounds(path.getBounds2D());
        path.moveTo(-100, 100);
        path.moveTo(1.125, 0.25);
        path.lineTo(10.375, 0.25);
        path.quadTo(16.5, 4, 10, 8);
        path.curveTo(7, 14, 2, 13, 1, 8);
        current(path);
        path.closePath();
        path.closePath();
        current(path);
        bounds(path.getBounds2D());
        bounds(path.getBounds());
        segments(path.getPathIterator(null));
        segments(path.getPathIterator(null, 1.0));
        System.out.println("curves " + path.contains(6, 4) + " " + path.contains(15, 4)
                + " " + path.intersects(11, 3, 1, 1) + " " + path.contains(4, 3, 1, 1));

        AffineTransform tx = new AffineTransform(2, 0.5, -0.25, 3, 4, -1);
        Path2D copy = (Path2D) path.clone();
        System.out.println("clone " + (copy != path) + " " + (copy instanceof GeneralPath));
        Shape transformed = path.createTransformedShape(tx);
        segments(path.getPathIterator(tx));
        AffineTransform live = new AffineTransform();
        PathIterator cursor = path.getPathIterator(live);
        live.translate(3.5, 4.25);
        segments(cursor);
        segments(transformed.getPathIterator(null));
        copy.transform(tx);
        current(copy);
        segments(copy.getPathIterator(null));
        copy.reset();
        current(copy);
        System.out.println("reset " + copy.getWindingRule() + " " + copy.getPathIterator(null).isDone());
        current(path);
        path.lineTo(1, 3);
        current(path);
    }

    private static void box(Path2D p, int a, int b) {
        p.moveTo(a, a);
        p.lineTo(b, a);
        p.lineTo(b, b);
        p.lineTo(a, b);
    }

    private static void winding(Path2D p) {
        box(p, 0, 12);
        p.closePath();
        box(p, 3, 9); // Leave this contour open. Area queries implicitly close it.
        for (int rule : new int[]{Path2D.WIND_NON_ZERO, Path2D.WIND_EVEN_ODD}) {
            p.setWindingRule(rule);
            System.out.println("winding " + p.getWindingRule());
            for (double x : new double[]{-1, 0, 1, 4, 11, 12}) {
                Point2D point = new Point2D.Double(x, 5);
                System.out.println(p.contains(x, 5) + " " + p.contains(point) + " "
                        + Path2D.contains(p.getPathIterator(null), point) + " "
                        + Path2D.contains(p.getPathIterator(null), x, 5));
            }
            for (double x : new double[]{-3, -1, 0.5, 2, 5, 11, 12}) {
                Rectangle2D r = new Rectangle2D.Double(x, 4, 2, 2);
                System.out.println(p.contains(r) + " " + p.contains(x, 4, 2, 2) + " "
                        + p.intersects(r) + " " + p.intersects(x, 4, 2, 2));
                System.out.println(Path2D.contains(p.getPathIterator(null), r) + " "
                        + Path2D.intersects(p.getPathIterator(null), r) + " "
                        + Path2D.contains(p.getPathIterator(null), x, 4, 2, 2) + " "
                        + Path2D.intersects(p.getPathIterator(null), x, 4, 2, 2));
            }
            System.out.println(p.intersects(1, 1, 0, 1) + " " + p.contains(1, 1, -1, 1)
                    + " " + p.contains(Double.NaN, 3));
        }
    }

    private static void append() {
        Path2D.Float src = new Path2D.Float(Path2D.WIND_EVEN_ODD);
        src.moveTo(2f, 1f);
        src.lineTo(4f, 1f);
        src.quadTo(6f, 3f, 4f, 5f);
        src.curveTo(3f, 5f, 2f, 4f, 2f, 1f);
        Path2D.Double dst = new Path2D.Double();
        dst.append(src, true); // Empty destination keeps the initial move.
        dst.append(src.getPathIterator(null), true); // Identical endpoints.
        dst.closePath();
        dst.append(src, true); // Closed contour always requires a connection.
        dst.append(src, false);
        segments(dst.getPathIterator(null));
        AffineTransform tx = AffineTransform.getTranslateInstance(1.5, -3);
        segments(new Path2D.Double(src, tx).getPathIterator(null));
        segments(new Path2D.Float(dst).getPathIterator(null));
        Path2D p = new GeneralPath(src);
        src.reset();
        p.lineTo(123.456789, 3);
        current(p);
        segments(p.getPathIterator(null));
    }

    private static void errors(Path2D p) {
        try { p.lineTo(1, 1); }
        catch (IllegalPathStateException expected) { System.out.println("line"); }
        try { p.quadTo(1, 2, 3, 4); }
        catch (IllegalPathStateException expected) { System.out.println("quad"); }
        try { p.curveTo(1, 2, 3, 4, 5, 6); }
        catch (IllegalPathStateException expected) { System.out.println("cubic"); }
        try { p.closePath(); }
        catch (IllegalPathStateException expected) { System.out.println("close"); }
        try { p.setWindingRule(7); }
        catch (IllegalArgumentException expected) { System.out.println("rule " + p.getWindingRule()); }
        try { new Path2D.Double(-1); }
        catch (IllegalArgumentException expected) { System.out.println("constructor rule"); }
        p.moveTo(1, 1);
        try { p.getPathIterator(null).currentSegment(new double[1]); }
        catch (ArrayIndexOutOfBoundsException expected) { System.out.println("short buffer"); }
        try { p.transform(null); }
        catch (NullPointerException expected) { System.out.println("null transform"); }
    }

    public static void main(String[] args) {
        exercise(new Path2D.Double(Path2D.WIND_EVEN_ODD, 1));
        exercise(new Path2D.Float());
        exercise(new GeneralPath(Path2D.WIND_NON_ZERO, 1));
        append();
        winding(new Path2D.Double());
        winding(new GeneralPath());
        errors(new Path2D.Float());
    }
}
