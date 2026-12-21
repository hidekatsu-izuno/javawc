import java.awt.Rectangle;
import java.awt.geom.Rectangle2D;
import java.awt.geom.RectangularShape;

public class RectangleGeometryProbe {
    private static void check(Rectangle2D rect) {
        RectangularShape shape = rect;
        Rectangle2D copy = (Rectangle2D) shape.clone();
        if (copy == rect || copy.getClass() != rect.getClass() || !copy.equals(rect))
            throw new AssertionError();
        System.out.println(rect.toString());
        System.out.println(shape.getBounds().toString());
        System.out.println(rect.hashCode() + " " + rect.equals(null) + " "
                + rect.equals("rectangle") + " " + rect.equals(new Rectangle(1, 2, 3, 4)));
        for (double[] segment : new double[][] {
                {-3, 2, 10, 2}, {4, 10, 4, -10}, {-3, -3, 0, 0},
                {-3, -3, 10, 10}, {-10, 2, 2, 20}, {2, 2, 2, 2},
                {2, -1, 2, 10}, {6, 8, 4, 6}, {1, 2, 100, 100}
        }) {
            System.out.println(rect.intersectsLine(segment[0], segment[1], segment[2], segment[3]));
        }
        copy.setRect(0, 0, 1, 1);
        System.out.println(rect.equals(copy) + " " + rect.getX());
    }

    public static void main(String[] args) {
        check(new Rectangle2D.Double(1, 2, 3, 4));
        check(new Rectangle2D.Float(-1.25f, 1.9f, 3.125f, 4.5f));
        check(new Rectangle2D.Double(-1, -2, -3, 4));
        check(new Rectangle2D.Float(0, 0, 0, 0));
        check(new Rectangle(1, 2, 3, 4));
        Rectangle2D nan = new Rectangle2D.Double(Double.NaN, 1, 2, 3);
        System.out.println(nan.equals(nan) + " " + nan.hashCode());
    }
}
