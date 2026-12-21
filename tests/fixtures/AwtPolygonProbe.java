import java.awt.*;
import java.awt.geom.*;

@SuppressWarnings("deprecation")
public class AwtPolygonProbe extends Polygon {
    private static void bounds(Rectangle r) {
        System.out.println(r.x + "," + r.y + ":" + r.width + "," + r.height);
    }

    private static void path(PathIterator it) {
        double[] xy = new double[6];
        System.out.println(it.getWindingRule());
        while (!it.isDone()) {
            int kind = it.currentSegment(xy);
            if (kind == PathIterator.SEG_CLOSE) System.out.println("close");
            else System.out.println(kind + ":" + xy[0] + "," + xy[1]);
            it.next();
        }
    }

    public static void main(String[] args) {
        AwtPolygonProbe empty = new AwtPolygonProbe();
        bounds(empty.getBounds());
        path(empty.getPathIterator(null));
        System.out.println(empty.bounds == null);
        empty.addPoint(2, 5);
        empty.addPoint(4, 1);
        bounds(empty.getBoundingBox());
        empty.addPoint(-2, 9);
        bounds(empty.bounds);
        empty.translate(5, -5);
        bounds(empty.bounds);
        empty.reset();
        System.out.println(empty.npoints + ":" + empty.xpoints.length + ":" + (empty.bounds == null));
        int[] x = {0, 12, 0, 42}, y = {0, 0, 12, 42};
        Polygon p = new Polygon(x, y, 3);
        x[1] = 0;
        y[0] = 2;
        bounds(p.getBounds());
        System.out.println(p.xpoints.length + ":" + p.ypoints.length);
        System.out.println(p.contains(1, 1) + ":" + p.inside(10, 10));
        System.out.println(p.contains(new Point(1, 2)) + ":" + p.contains(new Point2D.Double(10, 10)));
        System.out.println(p.contains(1., 1., 2., 2.) + ":" + p.intersects(9., 9., 2., 2.));
        Shape shape = p;
        Rectangle r = new Rectangle(1, 1, 2, 2);
        System.out.println(shape.contains(r) + ":" + shape.intersects(r));
        path(shape.getPathIterator(AffineTransform.getTranslateInstance(4, 6), .5));
        p.getBounds().x = 7;
        p.xpoints[0] = -5;
        bounds((Rectangle)p.getBounds2D());
        p.invalidate();
        bounds(p.getBounds());
        p.addPoint(-4, -6);
        p.addPoint(-4, 20);
        System.out.println(p.npoints + ":" + p.xpoints.length);
        bounds(p.getBounds());
        for (int n : new int[] {-1, 5}) {
            try {
                new Polygon(x, y, n);
                throw new AssertionError();
            } catch (IndexOutOfBoundsException | NegativeArraySizeException e) {
                System.out.println(e.getMessage());
            }
        }
    }
}
