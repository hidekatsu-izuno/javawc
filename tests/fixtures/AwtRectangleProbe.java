import java.awt.*;
import java.awt.geom.Rectangle2D;

public class AwtRectangleProbe {
    public static void main(String[] args) {
        Point p = new Point(4, -5);
        Dimension size = new Dimension(6, 9);
        Rectangle r = new Rectangle(p, size);
        System.out.println(new Rectangle(p));
        System.out.println(new Rectangle(size));
        System.out.println(r.equals(new Rectangle2D.Double(4, -5, 6, 9)));
        r.getSize().width = 88;
        r.getLocation().x = 99;
        System.out.println(r);
        r.move(1,2);
        r.resize(3,4);
        System.out.println(r);
        r.setLocation(p);
        r.setSize(size);
        System.out.println(r.contains(p));
        r.setLocation(1,2);
        r.setSize(5,6);
        for (int a : new int[]{-2147483648,-8,-1,0,1,7,2147483647}) {
            for (int b : new int[]{-2147483648,-1,0,1,2147483647}) {
                Rectangle v = new Rectangle(a,b,b,a);
                Rectangle t = new Rectangle(v);
                t.translate(b,a);
                System.out.println(t);
                t = new Rectangle(v);
                t.grow(b,a);
                System.out.println(t);
                System.out.println(r.union(v));
                System.out.println(v.union(r));
                v.add(new Point(a,b));
                v.add(8,9);
                System.out.println(v);
                System.out.println(r.contains(a,b,0,0));
                System.out.println(v.contains(r));
            }
        }
    }
}
