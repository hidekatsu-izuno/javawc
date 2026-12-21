import java.awt.color.ColorSpace;
import java.awt.image.*;
import java.util.Arrays;

public class ColorCoercionProbe {
    static void raw(Raster r) {
        System.out.println(Arrays.toString(r.getPixels(r.getMinX(),r.getMinY(),
            r.getWidth(),r.getHeight(),(int[])null)));
    }

    static void image(int type) {
        BufferedImage im=new BufferedImage(6,1,type);
        WritableRaster r=im.getRaster();
        DataBuffer bank=r.getDataBuffer();
        ColorModel original=im.getColorModel();
        im.setRGB(0,0,6,1,new int[]{0x00123456,0x0100ff00,0x400088ff,
            0x80664422,0xfe123456,0xffabcdef},0,6);
        if (original.hasAlpha()) r.setPixel(0,0,new int[]{7,5,3,0});
        System.out.println("image "+type);
        for (boolean pre : new boolean[]{true,true,false,false,true}) {
            ColorModel before=im.getColorModel();
            im.coerceData(pre);
            ColorModel now=im.getColorModel();
            System.out.println(im.getType()+" "+im.isAlphaPremultiplied()+" "+now.isAlphaPremultiplied()
                +" "+(now==before)+" "+original.isAlphaPremultiplied()+" "+now.equals(original)
                +" "+(r==im.getRaster())+" "+(bank==r.getDataBuffer()));
            raw(r);
            System.out.println(Arrays.toString(im.getRGB(0,0,6,1,null,0,6)));
            im.setRGB(5,0,0x7132bc84);
            System.out.println(im.getRGB(5,0));
        }
    }

    static void child(int type) {
        BufferedImage im=new BufferedImage(4,2,type);
        WritableRaster r=im.getRaster();
        for (int y=0;y<2;y++) for(int x=0;x<4;x++)
            r.setPixel(x,y,new int[]{87,35,196,40+x*21+y*31});
        WritableRaster view=r.createWritableChild(1,0,2,2,-3,8,null);
        ColorModel base=im.getColorModel();
        ColorModel pre=base.coerceData(view,true);
        raw(r);
        System.out.println(pre.isAlphaPremultiplied()+" "+im.isAlphaPremultiplied()+" "
            +(pre==pre.coerceData(null,true))+" "+(base==im.getColorModel()));
        ColorModel straight=pre.coerceData(view,false);
        System.out.println(base.equals(straight)+" "+(base==straight));
        raw(r);
        BufferedImage sub=im.getSubimage(1,0,2,2);
        sub.coerceData(true);
        raw(r);
        System.out.println(sub.getType()+" "+im.isAlphaPremultiplied()+" "+sub.isAlphaPremultiplied()
            +" "+sub.getRGB(0,0)+" "+im.getRGB(1,0));
        try { base.coerceData(null,true); }
        catch (NullPointerException e) { System.out.println("null"); }
    }

    static void custom(int space) {
        BufferedImage src=new BufferedImage(3,1,BufferedImage.TYPE_INT_ARGB);
        ColorConvertOp op=new ColorConvertOp(ColorSpace.getInstance(space),null);
        BufferedImage im=op.createCompatibleDestImage(src,null);
        WritableRaster r=im.getRaster();
        int n=r.getNumBands();
        for(int x=0;x<3;x++){
            int[] values=new int[n];
            Arrays.fill(values,86);
            values[n-1]=127*x;
            r.setPixel(x,0,values);
        }
        for(boolean pre:new boolean[]{true,false}){
            im.coerceData(pre);
            System.out.println(space+" "+im.isAlphaPremultiplied()+" "+im.getColorModel().isAlphaPremultiplied());
            raw(r);
        }
    }

    public static void main(String[] args) {
        for(int type=1;type<=13;type++) image(type);
        child(BufferedImage.TYPE_INT_ARGB);
        child(BufferedImage.TYPE_4BYTE_ABGR);
        custom(ColorSpace.CS_GRAY);
        custom(ColorSpace.CS_LINEAR_RGB);
        custom(ColorSpace.CS_sRGB);
        ColorModel indexed=new BufferedImage(1,1,BufferedImage.TYPE_BYTE_INDEXED).getColorModel();
        try { indexed.coerceData(null,false); }
        catch (UnsupportedOperationException e) { System.out.println("indexed"); }
    }
}
