import java.awt.Shape;
import java.awt.geom.*;
import java.util.Arrays;

public class CurveGeometryProbe {
    private static void show(Shape s) {
        for (double px : new double[] {-1.25, 0.75, 2.25, 4.75, 8.25}) {
            for (double py : new double[] {-0.75, 0.25, 1.75, 3.75}) {
                Rectangle2D box = new Rectangle2D.Double(px, py, 0.875, 0.625);
                System.out.println(s.contains(px, py) + " " + s.contains(new Point2D.Double(px, py))
                        + " " + s.contains(box) + " " + s.contains(px, py, 0.875, 0.625)
                        + " " + s.intersects(box) + " " + s.intersects(px, py, 0.875, 0.625));
            }
        }
        System.out.println(s.intersects(-10, -10, 20, 20) + " " + s.intersects(2, 1, 0, 1));
        Rectangle2D r = s.getBounds2D();
        System.out.println(r.getX()+" "+r.getY()+" "+r.getWidth()+" "+r.getHeight());
        PathIterator it = s.getPathIterator(AffineTransform.getTranslateInstance(1,-2));
        double[] values = new double[6];
        float[] singles = new float[6];
        while (!it.isDone()) {
            System.out.println(it.currentSegment(values)+" "+Arrays.toString(values));
            System.out.println(it.currentSegment(singles)+" "+Arrays.toString(singles));
            it.next();
        }
        try { it.currentSegment(values); }
        catch (java.util.NoSuchElementException expected) { System.out.println("end"); }
        it = s.getPathIterator(null, 0.5);
        while (!it.isDone()) {
            System.out.println(it.currentSegment(values)+" "+values[0]+" "+values[1]);
            it.next();
        }
    }
    static void roots(double... eq) {
        double[] result = new double[3];
        boolean cubic = eq.length == 4;
        int count = cubic ? CubicCurve2D.solveCubic(eq, result) : QuadCurve2D.solveQuadratic(eq, result);
        int inPlace = cubic ? CubicCurve2D.solveCubic(eq) : QuadCurve2D.solveQuadratic(eq);
        if (inPlace != count) throw new AssertionError();
        System.out.println(count);
        for (int i = 0; i < count; i++) {
            if (result[i] != eq[i]) throw new AssertionError();
            System.out.println(Math.round(result[i] * 1e10));
        }
    }

    public static void main(String[] args) {
        roots(1, 0, 0);
        roots(6, 2, 0);
        roots(1, 0, 1);
        roots(4, -4, 1);
        roots(6, -5, 1);
        roots(-6, 11, -6, 1);
        roots(2, -3, 0, 1);
        roots(-8, 12, -6, 1);
        roots(1, 1, 0, 1);
        roots(6, -5, 1, 0);
        QuadCurve2D.Double q = new QuadCurve2D.Double(0,0,4,8,8,0);
        QuadCurve2D.Float right = new QuadCurve2D.Float();
        System.out.println(q.ctrlx+" "+q.getCtrlPt().getY()+" "+q.getFlatness());
        show(q);
        q.subdivide(q,right);
        show(q);
        show(right);
        CubicCurve2D.Float cubic = new CubicCurve2D.Float(0,0,2,8,6,-4,8,0);
        cubic.ctrlx1 = 3;
        System.out.println(cubic.getCtrlP1().getX()+" "+cubic.getFlatnessSq());
        show(cubic);
        CubicCurve2D.Double left = new CubicCurve2D.Double();
        CubicCurve2D.subdivide(cubic,left,null);
        show(left);
        double[] tmp = new double[15];
        tmp[3]=2; tmp[4]=4; tmp[5]=6; tmp[6]=8; tmp[7]=8;
        CubicCurve2D.subdivide(tmp,1,tmp,1,tmp,7);
        System.out.println(Arrays.toString(tmp));
        left.setCurve(tmp,7);
        System.out.println(left.getFlatness()+" "+CubicCurve2D.getFlatness(tmp,7));
        try { QuadCurve2D.getFlatness(tmp,11); }
        catch (ArrayIndexOutOfBoundsException expected) { System.out.println("short"); }
    }
}
