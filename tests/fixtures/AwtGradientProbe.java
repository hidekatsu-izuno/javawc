import java.awt.*;
import java.awt.MultipleGradientPaint.*;
import java.awt.geom.*;
import java.awt.image.*;
import java.util.Arrays;

public class AwtGradientProbe {
    static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }
    static void sample(MultipleGradientPaint paint, int x, int y, int width) {
        Rectangle area = new Rectangle(x, y, width, 1);
        AffineTransform device = new AffineTransform();
        PaintContext ctx = paint.createContext(ColorModel.getRGBdefault(), area, area, device,
            new RenderingHints(RenderingHints.KEY_RENDERING, RenderingHints.VALUE_RENDER_DEFAULT));
        device.translate(4, 5);
        Raster row = ctx.getRaster(x, y, width, 1);
        System.out.println(paint.getCycleMethod().name());
        System.out.println(paint.getColorSpace().name());
        System.out.println(paint.getTransparency());
        for (int i = 0; i < width; i++) {
            System.out.println(ctx.getColorModel().getRGB(row.getDataElements(i, 0, null)));
        }
        ctx.dispose();
    }
    public static void main(String[] args) {
        check(CycleMethod.values().length == 3 && ColorSpaceType.values().length == 2);
        check(CycleMethod.valueOf("REFLECT") == CycleMethod.REFLECT);
        check(ColorSpaceType.valueOf("SRGB") == ColorSpaceType.SRGB);
        float[] stops = {0, .5f, 1};
        Color[] colors = {Color.RED, Color.GREEN, Color.BLUE};
        Point2D start = new Point2D.Double(0,0), end = new Point2D.Double(8,0);
        LinearGradientPaint line = new LinearGradientPaint(start, end, stops, colors);
        end.setLocation(16, 0);
        line.getStartPoint().setLocation(1, 1);
        line.getFractions()[0] = 1;
        line.getColors()[0] = Color.WHITE;
        check(line.getStartPoint().getX() == 0 && line.getEndPoint().getX() == 8);
        check(line.getColors()[0] == Color.RED && line.getFractions()[0] == 0);
        sample(line, -1, 0, 12);
        sample(new LinearGradientPaint(0,0,8,0,stops,colors,CycleMethod.REPEAT),-2,0,13);
        sample(new LinearGradientPaint(0,0,8,0,stops,colors,CycleMethod.REFLECT),-2,0,13);
        AffineTransform t = AffineTransform.getScaleInstance(2, 1);
        line = new LinearGradientPaint(start, end, stops, colors, CycleMethod.NO_CYCLE,
            ColorSpaceType.LINEAR_RGB, t);
        t.setToIdentity();
        line.getTransform().setToIdentity();
        check(line.getTransform().getScaleX() == 2);
        sample(line, 15, 0, 5);
        RadialGradientPaint radial = new RadialGradientPaint(0,0,8,stops,colors);
        check(radial.getFocusPoint().getX()==0 && radial.getRadius()==8);
        sample(radial, -8, 0, 18);
        radial = new RadialGradientPaint(new Rectangle2D.Double(-8,-3,16,6),stops,colors,CycleMethod.NO_CYCLE);
        check(radial.getTransform().getScaleY()==3 && radial.getCenterPoint().getX()==0);
        sample(radial, 0, 0, 10);
        radial = new RadialGradientPaint(0,0,8,2,0,stops,colors,CycleMethod.NO_CYCLE);
        sample(radial, 2, 0, 7);
        float[] inside = {.25f,.75f};
        Color[] translucent = {Color.BLUE, new Color(30, 50, 170, 100)};
        line = new LinearGradientPaint(0,0,8,0,inside,translucent);
        inside[0]=0;
        translucent[0]=Color.RED;
        check(Arrays.equals(line.getFractions(),new float[]{0,.25f,.75f,1}));
        check(line.getColors()[0]==Color.BLUE && line.getColors()[1]==Color.BLUE);
        sample(line,0,0,9);
        try {new LinearGradientPaint(start,start,stops,colors); throw new AssertionError();}
        catch (IllegalArgumentException expected) {}
        try {new RadialGradientPaint(0,0,-1,stops,colors); throw new AssertionError();}
        catch (IllegalArgumentException expected) {}
        try {new LinearGradientPaint(0,0,1,1,new float[]{0,.5f,.5f},colors); throw new AssertionError();}
        catch (IllegalArgumentException expected) {}
        try {new RadialGradientPaint(1,1,1,stops,colors,null); throw new AssertionError();}
        catch (NullPointerException expected) {}
    }
}
