import java.awt.Color;
import java.awt.color.ColorSpace;

public class AwtColorProbe {
    public static void main(String[] args) {
        float[] hsb = new float[4];
        hsb[3]=9;
        for (int r : new int[]{0,12,255}) for (int g : new int[]{0,100,255}) for (int b : new int[]{0,45,255}) {
            if (Color.RGBtoHSB(r,g,b,hsb) != hsb || hsb[3]!=9) throw new AssertionError();
            for (int i=0;i<3;i++) System.out.println(Float.floatToIntBits(hsb[i]));
            System.out.println(Color.HSBtoRGB(hsb[0],hsb[1],hsb[2]));
            System.out.println(Color.getHSBColor(hsb[0]-.25f,hsb[1],hsb[2]).getRGB());
        }
        System.out.println(Color.getColor("javawc.missing.color"));
        System.out.println(Color.getColor("javawc.missing.color",0x112233));
        System.out.println(Color.getColor("javawc.missing.color",Color.RED)==Color.RED);
        ColorSpace s = ColorSpace.getInstance(ColorSpace.CS_sRGB);
        float[] a = {0.25f,0.75f,1};
        Color color = new Color(s,a,0.5f);
        a[1]=0;
        System.out.println(color.getRGB());
        System.out.println(color.getColorSpace()==s);
        for(float v:color.getComponents(null)) System.out.println(v);
        System.out.println(color.getColorComponents(s,null).length);
        float[] dst = new float[6];
        System.out.println(color.getComponents(s,dst)==dst);
        System.out.println(dst[3]);
        try { new Color(s,new float[]{1,2,1},1); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
    }
}
