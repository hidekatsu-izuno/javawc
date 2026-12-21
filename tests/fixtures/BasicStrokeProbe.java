import java.awt.BasicStroke;
import java.awt.Shape;
import java.awt.Stroke;
import java.awt.geom.Line2D;
import java.util.Arrays;

public class BasicStrokeProbe {
    static void describe(BasicStroke s) {
        System.out.println(s.getLineWidth() + ":" + s.getEndCap() + ":" + s.getLineJoin()
                + ":" + s.getMiterLimit() + ":" + Arrays.toString(s.getDashArray())
                + ":" + s.getDashPhase() + ":" + s.hashCode());
    }

    static void invalid(float width, int cap, int join, float miter, float[] dash, float phase) {
        try {
            new BasicStroke(width, cap, join, miter, dash, phase);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }

    static void outline(Stroke stroke) {
        Line2D.Double line = new Line2D.Double(0, 0, 20, 0);
        Shape shape = stroke.createStrokedShape(line);
        line.setLine(0, 10, 20, 10);
        System.out.println(shape.contains(-0.5, 0.25) + ":" + shape.contains(1.5, 0.25)
                + ":" + shape.contains(5.5, 0.25) + ":" + shape.contains(9.5, 0.25)
                + ":" + shape.contains(1.5, 2.0));
    }

    public static void main(String[] args) {
        describe(new BasicStroke());
        describe(new BasicStroke(0));
        describe(new BasicStroke(2, BasicStroke.CAP_ROUND, BasicStroke.JOIN_BEVEL));
        describe(new BasicStroke(3, BasicStroke.CAP_BUTT, BasicStroke.JOIN_ROUND, 0));
        float[] dashes = {4, 3, 5};
        BasicStroke stroke = new BasicStroke(2, 0, 0, 8, dashes, 0);
        dashes[0] = 7;
        stroke.getDashArray()[1] = 1;
        describe(stroke);
        System.out.println(stroke.equals(new BasicStroke(2, 0, 0, 8, new float[] {4, 3, 5}, 0)));
        System.out.println(stroke.equals(new BasicStroke(2, 0, 0, 8, dashes, 0)));
        System.out.println(new BasicStroke(2).equals(new BasicStroke(2, 2, 0, 10, null, -1)));
        System.out.println(stroke.equals(null));
        invalid(-1, 0, 0, 1, null, 0);
        invalid(1, 3, 0, 1, null, 0);
        invalid(1, 0, -1, 1, null, 0);
        invalid(1, 0, 0, 0, null, 0);
        invalid(1, 0, 0, 1, dashes, -1);
        invalid(1, 0, 0, 1, new float[] {1, -1}, 0);
        invalid(1, 0, 0, 1, new float[] {0, 0}, 0);
        invalid(1, 0, 0, 1, new float[0], 0);
        outline(new BasicStroke(2));
        outline(new BasicStroke(2, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
        outline(stroke);
    }
}
