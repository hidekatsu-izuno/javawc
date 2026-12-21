import java.awt.geom.*;

public class ArcGeometryProbe {
    private static long rounded(double value) { return Math.round(value * 100000); }
    private static void point(Point2D p) {
        System.out.println(rounded(p.getX()) + " " + rounded(p.getY()));
    }
    private static void show(Arc2D arc) {
        System.out.println(arc.getArcType() + " " + arc.getAngleStart() + " " + arc.getAngleExtent());
        point(arc.getStartPoint());
        point(arc.getEndPoint());
        Rectangle2D b = arc.getBounds2D();
        System.out.println(rounded(b.getX()) + " " + rounded(b.getY()) + " " +
                           rounded(b.getWidth()) + " " + rounded(b.getHeight()));
        System.out.println(arc.containsAngle(0) + " " + arc.containsAngle(90) + " "
                + arc.containsAngle(450) + " " + arc.containsAngle(-45));
        System.out.println(arc.contains(6, 3) + " " + arc.contains(7, 2) + " " + arc.contains(2, 1));
    }
    private static void regions(Arc2D arc) {
        double[][] rectangles = {
            {0,0,1,1}, {3,3,4,2}, {0,0,10,8}, {9,3,1,1}, {4,0,2,1},
            {-1,2,2,4}, {10,4,1,1}, {5,4,0,1}, {4,4,-1,1}, {7,2,1,4}
        };
        for (double[] r : rectangles) {
            Rectangle2D box = new Rectangle2D.Double(r[0],r[1],r[2],r[3]);
            System.out.println(arc.intersects(box) + " " + arc.contains(box) + " "
                    + arc.contains(r[0],r[1],r[2],r[3]));
        }
    }
    private static void path(Arc2D arc) {
        AffineTransform tx = new AffineTransform();
        PathIterator p = arc.getPathIterator(tx);
        arc.setAngleExtent(51);
        tx.translate(1.5, -2);
        System.out.println(p.getWindingRule());
        double[] values = new double[6];
        float[] floats = new float[6];
        while (!p.isDone()) {
            int tag = p.currentSegment(values);
            System.out.println(tag + " " + p.currentSegment(floats));
            for (int i = 0; i < (tag == 4 ? 0 : tag == 3 ? 6 : 2); i++) {
                System.out.println(rounded(values[i]) + " " + rounded(floats[i]));
            }
            p.next();
        }
        try { p.currentSegment(values); }
        catch (java.util.NoSuchElementException ex) { System.out.println(ex.getMessage()); }
    }
    public static void main(String[] args) throws Exception {
        for (String name : new String[]{"OPEN", "CHORD", "PIE"}) {
            System.out.println(Arc2D.class.getField(name).getInt(null));
        }
        System.out.println(new IllegalPathStateException().getMessage() == null);
        try { throw new IllegalPathStateException("missing move"); }
        catch (IllegalStateException ex) { System.out.println("unexpected superclass"); }
        catch (RuntimeException ex) { System.out.println(ex.getMessage()); }
        Arc2D.Double d = new Arc2D.Double(0, 0, 10, 8, 0, 90, Arc2D.PIE);
        d.setFrame(new Point2D.Double(1.5, 2.5), new java.awt.Dimension(6, 7));
        show(d);
        d.setFrame(0, 0, 10, 8);
        show(d);
        Arc2D.Float f = new Arc2D.Float();
        f.setArc(d);
        System.out.println(f.equals(d) + " " + (f.hashCode() == d.hashCode()));
        f.start = 90;
        f.setAngleExtent(-135);
        f.setArcType(Arc2D.CHORD);
        show(f);
        d.setArcByCenter(5,4,4,0,270,Arc2D.OPEN);
        d.setAngles(9,4,5,8);
        show(d);
        d.setFrame(0,0,10,8);
        d.setAngleStart(new Point2D.Double(5,0));
        show(d);
        for (double side : new double[] {-1, 1}) {
            d.setArcByTangent(new Point2D.Double(-2, side), new Point2D.Double(0, 0),
                    new Point2D.Double(-2, -side), 3);
            System.out.println(rounded(d.getCenterX()) + " " + rounded(d.getCenterY()) + " "
                    + rounded(d.getAngleStart()) + " " + rounded(d.getAngleExtent()) + " " + d.getArcType());
        }
        for (int kind = 0; kind <= 2; kind++) {
            for (double span : new double[] {0, 90, -135, 300, -400}) {
                d.setArc(0, 0, 10, 8, 30, span, kind);
                regions(d);
                path(d);
            }
        }
        path(new Arc2D.Float(0,0,-1,4,0,180,Arc2D.OPEN));
        d.setArc(0,0,10,8,30,300,Arc2D.PIE);
        PathIterator shortBuffer = d.getPathIterator(null);
        try { shortBuffer.currentSegment(new double[1]); }
        catch (ArrayIndexOutOfBoundsException ex) { System.out.println("short buffer"); }
        try { d.setArcType(-1); }
        catch (IllegalArgumentException ex) { System.out.println("invalid " + d.getArcType()); }
    }
}
