import java.awt.*;
import java.awt.geom.*;
import java.awt.image.BufferedImage;

public class GraphicsPathProbe implements Shape {
    private final int winding;
    private final double[][] points;
    int calls;
    GraphicsPathProbe(int winding, double[][] points) {
        this.winding = winding;
        this.points = points;
    }
    public PathIterator getPathIterator(AffineTransform transform) {
        calls++;
        return new PathIterator() {
            int index;
            public int getWindingRule() { return winding; }
            public boolean isDone() { return index == points.length; }
            public void next() { index++; }
            public int currentSegment(double[] coords) {
                double[] p = points[index];
                int n = p.length - 1;
                if (transform == null) System.arraycopy(p, 1, coords, 0, n);
                else transform.transform(p, 1, coords, 0, n / 2);
                return (int) p[0];
            }
            public int currentSegment(float[] coords) {
                double[] temp = new double[6];
                int kind = currentSegment(temp);
                for (int i = 0; i < 6; i++) coords[i] = (float) temp[i];
                return kind;
            }
        };
    }
    public PathIterator getPathIterator(AffineTransform t, double flatness) { throw new AssertionError(); }
    public Rectangle getBounds() { throw new AssertionError(); }
    public Rectangle2D getBounds2D() { throw new AssertionError(); }
    public boolean contains(Point2D p) { throw new AssertionError(); }
    public boolean contains(double x, double y) { throw new AssertionError(); }
    public boolean contains(double x, double y, double w, double h) { throw new AssertionError(); }
    public boolean contains(Rectangle2D r) { throw new AssertionError(); }
    public boolean intersects(Rectangle2D r) { throw new AssertionError(); }
    public boolean intersects(double x, double y, double w, double h) { throw new AssertionError(); }

    static void pixels(Shape path, int crop) {
        BufferedImage image = new BufferedImage(12, 10, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        g.setClip(path);
        if (crop == 1) g.clipRect(2, 2, 8, 6);
        if (crop == 2) g.clip(new GraphicsPathProbe(1, new double[][] {
            {0,2,2}, {1,10,2}, {1,10,8}, {1,2,8}, {4}
        }));
        Shape saved = g.getClip();
        if (crop != 0) {
            // Area may move a curve intersection just below an integer edge.
            Rectangle2D b = saved.getBounds2D();
            if (Math.abs(b.getX() - 2) > 0.000001 || Math.abs(b.getY() - 2) > 0.000001 ||
                Math.abs(b.getWidth() - 8) > 0.000001 || Math.abs(b.getHeight() - 6) > 0.000001)
                throw new AssertionError();
            printBounds(saved.getBounds());
        }
        g.setClip(null);
        g.setClip(saved);
        g.fillRect(0, 0, 12, 10);
        g.dispose();
        for (int y = 0; y < 10; y++) {
            int row = 0;
            for (int x = 0; x < 12; x++) if (image.getRGB(x, y) != 0) row |= 1 << x;
            System.out.print(row + " ");
        }
        System.out.println();
    }

    static void printBounds(Rectangle b) {
        System.out.println(b.x + "/" + b.y + "/" + b.width + "/" + b.height);
    }

    static void curveBounds(Shape shape) {
        Graphics2D g = new BufferedImage(12, 10, BufferedImage.TYPE_INT_ARGB).createGraphics();
        for (int left = 1; left <= 5; left++) {
            for (int bottom = 7; bottom <= 10; bottom++) {
                g.setClip(shape);
                g.clipRect(left, 2, 12 - 2 * left, bottom - 2);
                printBounds(g.getClipBounds());
                Shape snapshot = g.getClip();
                printBounds(snapshot.getBounds());
                System.out.println(snapshot.getBounds2D().getX());
                if (left == 2 || left == 3) {
                    // The contour may be traversed in either direction.
                    PathIterator it = snapshot.getPathIterator(null);
                    double[] coords = new double[6];
                    while (!it.isDone()) {
                        if (it.currentSegment(coords) == PathIterator.SEG_QUADTO && coords[0] < 6) {
                            System.out.println(coords[0] + "/" + coords[1]);
                        }
                        it.next();
                    }
                }
                printBounds(g.getClipBounds());
            }
        }
        g.dispose();
    }

    static void iterate(Shape shape) {
        AffineTransform tx = new AffineTransform(2, 0, 0, 1, 0.25, 2);
        PathIterator it = shape.getPathIterator(tx);
        System.out.print(it.getWindingRule());
        while (!it.isDone()) {
            double[] d = new double[6];
            float[] f = new float[6];
            int kind = it.currentSegment(d);
            if (kind != it.currentSegment(f)) throw new AssertionError();
            System.out.print(" " + kind);
            for (int i=0; i<6; i++) {
                if ((float)d[i] != f[i]) throw new AssertionError();
                System.out.print("/" + d[i]);
            }
            it.next();
        }
        System.out.println();
        it = shape.getPathIterator(null, 0.5);
        int count = 0;
        while (!it.isDone()) {
            int kind = it.currentSegment(new double[2]);
            if (kind == 2 || kind == 3) throw new AssertionError();
            it.next();
            count++;
        }
        System.out.println(count);
    }

    public static void main(String[] args) {
        double[][] rings = {{0,1,1},{1,11,1},{1,11,9},{1,1,9},{4},
                            {0,4,3},{1,8,3},{1,8,7},{1,4,7},{4}};
        for (int rule = 0; rule < 2; rule++) {
            GraphicsPathProbe shape = new GraphicsPathProbe(rule, rings);
            Shape copy = new AffineTransform().createTransformedShape(shape);
            System.out.println(copy.contains(2,4) + "/" + copy.contains(5,4) + "/" + shape.calls);
            pixels(copy, 0);
            pixels(shape, 1);
            pixels(shape, 2);
        }
        GraphicsPathProbe lens = new GraphicsPathProbe(1, new double[][] {
            {0,1,5}, {2,6,-3,11,5}, {3,11,10,1,10,1,5}, {4}});
        Shape warped = new AffineTransform(1, 0, 0.25, 1, 0.5, 0.25).createTransformedShape(lens);
        lens.points[0][1] = 45;
        Rectangle2D b = warped.getBounds2D();
        System.out.println(b.getX() + "/" + b.getY() + "/" + b.getWidth() + "/" + b.getHeight());
        System.out.println(warped.contains(6,4) + "/" + warped.contains(1,1) + "/" + lens.calls);
        iterate(warped);
        iterate(new Rectangle2D.Float(1.5f, 2.5f, 4, 5));
        iterate(new Rectangle(3, 4, 5, 6));
        lens.points[0][1] = 1;
        pixels(lens, 0);
        pixels(lens, 1);
        curveBounds(lens);
    }
}
