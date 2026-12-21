import java.awt.RenderingHints;
import java.awt.color.*;
import java.awt.geom.*;
import java.awt.image.*;
import java.util.Arrays;

public class ColorConvertOpProbe {
    static ColorSpace rgb=ColorSpace.getInstance(ColorSpace.CS_sRGB);
    static ColorSpace gray=ColorSpace.getInstance(ColorSpace.CS_GRAY);
    static ColorSpace linear=ColorSpace.getInstance(ColorSpace.CS_LINEAR_RGB);
    static void show(BufferedImage im) {
        System.out.println(im.getType()+" "+im.getColorModel().hasAlpha()+" "+im.getColorModel().isAlphaPremultiplied()
            +" "+im.getColorModel().getColorSpace().isCS_sRGB());
        raster(im.getRaster());
    }
    static void raster(Raster r) {
        System.out.println(r.getMinX()+","+r.getMinY()+" "+r.getNumBands()+" "
            +Arrays.toString(r.getPixels(r.getMinX(),r.getMinY(),r.getWidth(),r.getHeight(),(int[])null)));
    }
    public static void main(String[] args) {
        RenderingHints hints=new RenderingHints(RenderingHints.KEY_RENDERING,RenderingHints.VALUE_RENDER_QUALITY);
        ColorConvertOp op=new ColorConvertOp(gray,hints);
        BufferedImage src=new BufferedImage(4,2,BufferedImage.TYPE_INT_RGB);
        int[] p={0,0xff0000,0x00ff00,0x0000ff,0xffffff,0x808080,0x123456,0xabcdef};
        src.setRGB(0,0,4,2,p,0,4);
        System.out.println((op.getRenderingHints()==hints)+" "+(op.getICC_Profiles()==null));
        BufferedImage g=op.filter(src,null);
        show(g);
        show(new ColorConvertOp(rgb,null).filter(g,null));
        BufferedImage lin=new ColorConvertOp(linear,null).filter(src,null);
        show(lin);
        System.out.println(Arrays.toString(lin.getRGB(0,0,4,2,null,0,4)));
        show(new ColorConvertOp(ColorSpace.getInstance(ColorSpace.CS_CIEXYZ),null).filter(src,null));
        BufferedImage indexed=new BufferedImage(2,1,BufferedImage.TYPE_BYTE_INDEXED);
        indexed.setRGB(0,0,0xffff0000);
        indexed.setRGB(1,0,0xff0000ff);
        show(op.filter(indexed,null));
        BufferedImage alpha=new BufferedImage(4,1,BufferedImage.TYPE_INT_ARGB);
        alpha.setRGB(0,0,4,1,new int[]{0xffff0000,0x8000ff00,0x400000ff,0xffffff},0,4);
        show(op.filter(alpha,null));
        for (ColorConvertOp identity : new ColorConvertOp[] {
                new ColorConvertOp(null), new ColorConvertOp(rgb, rgb, null),
                new ColorConvertOp(new ICC_Profile[]{ICC_Profile.getInstance(ColorSpace.CS_sRGB)}, null)
        }) {
            BufferedImage background = new BufferedImage(4, 1, BufferedImage.TYPE_INT_ARGB);
            background.setRGB(0, 0, 4, 1, new int[] {
                    0xff000000, 0xff0000ff, 0xffff0000, 0xff123456
            }, 0, 4);
            if (identity.filter(alpha, background) != background) throw new AssertionError();
            show(background);
        }
        BufferedImage out=new BufferedImage(4,2,BufferedImage.TYPE_BYTE_GRAY);
        System.out.println(new ColorConvertOp(null).filter(src,out)==out);
        show(out);
        show(op.createCompatibleDestImage(src,src.getColorModel()));
        Raster rs=src.getRaster().createTranslatedChild(3,-4);
        ColorConvertOp pair=new ColorConvertOp(rgb,gray,null);
        raster(pair.filter(rs,null));
        raster(new ColorConvertOp(gray,rgb,null).filter(g.getRaster(),null));
        raster(new ColorConvertOp(rgb,linear,null).filter(rs,null));
        Rectangle2D b=pair.getBounds2D(rs);
        Point2D pt=op.getPoint2D(new Point2D.Double(1,2),null);
        System.out.println(b.getX()+" "+b.getY()+" "+op.getBounds2D(src).getWidth()+" "+pt.getX()+" "+pt.getY());
        ICC_Profile a=ICC_Profile.getInstance(ColorSpace.CS_sRGB);
        ICC_Profile z=ICC_Profile.getInstance(ColorSpace.CS_GRAY);
        ICC_Profile[] list={a,z};
        ColorConvertOp profiles=new ColorConvertOp(list,null);
        list[0]=z;
        profiles.getICC_Profiles()[1]=a;
        System.out.println((profiles.getICC_Profiles()[0]==a)+" "+(profiles.getICC_Profiles()[1]==z));
        raster(profiles.filter(rs,null));
        try {new ColorConvertOp(null).filter(src,null);}catch(IllegalArgumentException e){System.out.println("undefined");}
        try {op.filter(rs,null);}catch(IllegalArgumentException e){System.out.println("pair");}
        try {pair.filter(g.getRaster(),null);}catch(IllegalArgumentException e){System.out.println("bands");}
        try {op.filter(src,alpha);}catch(IllegalArgumentException e){System.out.println("size");}
        try {new ColorConvertOp((ColorSpace)null,null);}catch(NullPointerException e){System.out.println("null");}
    }
}
