import java.awt.Shape;
import java.awt.font.GlyphJustificationInfo;
import java.awt.geom.*;

public class DesktopGeometryProbe {
    static void show(Rectangle2D r) {
        System.out.println(r.getClass().getName() + " " + r.getX() + "," + r.getY() + " " + r.getWidth() + "x" + r.getHeight());
    }

    public static void main(String[] args) {
        Rectangle2D.Float a = new Rectangle2D.Float();
        Rectangle2D.Double b = new Rectangle2D.Double();
        Point2D low = new Point2D.Float(-2, -1);
        Point2D high = new Point2D.Double(5.5, 6.25);
        a.setFrameFromDiagonal(high, low);
        b.setFrameFromCenter(high, new Point2D.Float(3, 4));
        System.out.println(a.x + " " + a.y + " " + a.width + " " + a.height);
        System.out.println(b.x + " " + b.y + " " + b.width + " " + b.height);
        Shape s = a;
        System.out.println(s.contains(low) + " " + s.contains(high) + " " + s.contains(a) + " " + s.intersects(b));
        for (double x : new double[]{-3, -2, 0, 5.5, 8}) {
            System.out.println(a.outcode(x, 8) + " " + a.intersects(x, 0, 1, 1) + " " + a.contains(x, 0, 1, 1));
        }
        System.out.println(a.outcode(high) + " " + new Rectangle2D.Double().outcode(low));
        show(a.createUnion(b));
        show(b.createIntersection(a));
        show(a.createIntersection(new Rectangle2D.Float(12,12,1,1)));
        a.add(10, -4);
        b.add(low);
        show(a);
        show(b);
        a.add(b);
        show(a);

        GlyphJustificationInfo info = new GlyphJustificationInfo(2, true, 1, 3, 4, false, 2, 5, 6);
        System.out.println(info.weight + " " + info.growAbsorb + " " + info.growPriority + " "
                + info.growLeftLimit + " " + info.growRightLimit + " " + info.shrinkAbsorb + " "
                + info.shrinkPriority + " " + info.shrinkLeftLimit + " " + info.shrinkRightLimit);
        for (int bad : new int[]{-1, 4}) {
            try { new GlyphJustificationInfo(1, false, bad, 0, 0, false, 0, 0, 0); throw new AssertionError(); }
            catch (IllegalArgumentException expected) {}
        }
        try { new GlyphJustificationInfo(1, false, 0, 0, 0, false, 0, 0, -1); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
    }
}
