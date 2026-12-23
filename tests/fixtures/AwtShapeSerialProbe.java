import java.awt.*;
import java.awt.geom.*;
import java.io.*;

public class AwtShapeSerialProbe {
    static final class Triangle extends Polygon {
        private static final long serialVersionUID = 1L;
        Rectangle cached() { return bounds; }
    }

    static RectangularShape[] frames() {
        return new RectangularShape[] {
            new Rectangle(Integer.MIN_VALUE, -2, Integer.MAX_VALUE, -9),
            new Rectangle2D.Float(-0.0f, 2.5f, 10.25f, 8),
            new Rectangle2D.Double(1.25, -0.0, -5.75, 23),
            new Ellipse2D.Float(-2, 3, 5, 7),
            new Ellipse2D.Double(11, 13, 17, 19),
            new RoundRectangle2D.Float(2, 3, 5, 7, 2.25f, 3.5f),
            new RoundRectangle2D.Double(1, 3.5, 17, 11, -2, 6.25)
        };
    }

    public static void main(String[] args) throws Exception {
        if ("write".equals(args[0])) {
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[1]))) {
                for (RectangularShape frame : frames()) out.writeObject(frame);
                Triangle p = new Triangle();
                p.addPoint(0, 0);
                p.addPoint(10, 0);
                p.addPoint(0, 10);
                p.getBounds();
                p.xpoints[1] = 100;
                out.writeObject(p);
                out.writeObject(p.cached());
                out.writeObject(p.xpoints);
                out.writeObject(p.ypoints);
                out.writeObject(new Polygon());
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(new FileInputStream(args[1]))) {
                for (RectangularShape frame : frames()) {
                    Object result = in.readObject();
                    if (result.getClass() != frame.getClass() || !frame.equals(result))
                        throw new AssertionError(frame.getClass());
                }
                Triangle p = (Triangle) in.readObject();
                if (p.cached() != in.readObject() || p.xpoints != in.readObject() ||
                        p.ypoints != in.readObject() || p.npoints != 3 || p.xpoints.length != 4)
                    throw new AssertionError("polygon references");
                if (p.contains(25, 1) || p.getBounds().width != 10)
                    throw new AssertionError("cached bounds");
                p.invalidate();
                if (!p.contains(25, 1) || p.cached().width != 100)
                    throw new AssertionError("updated bounds");
                Polygon empty = (Polygon) in.readObject();
                empty.addPoint(3, -4);
                if (!empty.getBounds().equals(new Rectangle(3, -4, 0, 0)))
                    throw new AssertionError("empty polygon");
                System.out.println("shapes");
            }
        }
    }
}
