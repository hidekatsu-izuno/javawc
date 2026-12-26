import java.awt.geom.*;

public class OpenJdkGeometryProbe {
    static int failures;
    static void check(int id, boolean ok) {
        System.out.println("JDK-" + id + (ok ? " PASS" : " FAIL"));
        if (!ok) failures++;
    }
    public static void main(String[] args) {
        Point2D p = new Point2D.Double(-0.0, 2);
        Point2D q = new Point2D.Float(0, 2);
        check(6531667, p.equals(q) && q.equals(p) && p.hashCode() == q.hashCode());
        p = new Point2D.Double(Double.NaN, 1);
        q = new Point2D.Float(Float.NaN, 1);
        check(6180814, p.equals(p) && p.equals(q) && q.equals(p) && p.hashCode() == q.hashCode()
                && !p.equals(new Point2D.Double(Double.NaN, 2)));
        check(4896124, !Line2D.linesIntersect(1,1,1,1,2,2,2,2)
                && Line2D.linesIntersect(1,1,1,1,1,1,1,1)
                && Line2D.linesIntersect(1,1,1,1,0,0,2,2));
        check(6457965, !Line2D.linesIntersect(0.7360679774997885, -1.0898137920080397,
                1.545084971874736, -1.677599044300513, 0.4270509831248408, -0.8652998037182469,
                -0.38196601125010654, -0.27751455142577364)
                && Line2D.linesIntersect(2,2,0,0,0,2,2,0)
                && Line2D.linesIntersect(0,0,2,2,2,2,3,3));
        String matrix = new AffineTransform(Double.MAX_VALUE, 0, 0, 1, 0, -Double.MAX_VALUE).toString();
        check(8332319, matrix.contains(Double.toString(Double.MAX_VALUE))
                && matrix.contains(Double.toString(-Double.MAX_VALUE)) && !matrix.contains("Infinity"));
        if (failures != 0) throw new AssertionError(failures);
    }
}
