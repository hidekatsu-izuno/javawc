import java.awt.image.*;
import java.math.BigInteger;
import java.util.Arrays;

public class IndexPaletteProbe {
    static void image(int type, int count, int transfer) {
        int[] colors = new int[count];
        for (int i = 1; i < count; ++i) colors[i] = 0xff004080 + (i << 16);
        IndexColorModel palette = new IndexColorModel(8, count, colors, 0, true, 0, transfer);
        BufferedImage image;
        try {
            image = new BufferedImage(5, 2, type, palette);
        } catch (IllegalArgumentException invalid) {
            System.out.println("invalid " + type + " " + count + " " + transfer);
            return;
        }
        WritableRaster raster = image.getRaster();
        raster.setSample(2, 1, 0, count - 1);
        image.setRGB(3, 1, colors[count - 1]);
        System.out.println(image.getType() + " " + (image.getColorModel() == palette)
            + " " + image.getTransparency() + " " + raster.getSampleModel().getSampleSize(0)
            + " " + image.getRGB(2, 1) + " " + raster.getSample(3, 1, 0));
    }

    static void check(IndexColorModel m) {
        int[] table=new int[m.getMapSize()];
        m.getRGBs(table);
        System.out.println(m.getPixelSize()+" "+m.getTransferType()+" "+m.getTransparency()+" "
            +m.getTransparentPixel()+" "+m.hasAlpha()+" "+m.isValid()+" "+m.getValidPixels().toString(16));
        System.out.println(Arrays.toString(table));
        for(int i=-1;i<=table.length;i++) {
            Object v=m.getTransferType()==0 ? new byte[]{(byte)i} : new short[]{(short)i};
            System.out.println(i+" "+m.isValid(i)+" "+m.getRGB(i)+" "+m.getRGB(v));
        }
        Object p=null;
        for(int rgb : new int[]{0,0xff010203,0xff00ff00,0xffcccccc,0x60ffffff}) {
            Object prev=p;
            p=m.getDataElements(rgb,p);
            System.out.println((p==prev)+" "+Arrays.deepToString(new Object[]{p})+" "
                +m.getDataElement(new int[]{rgb>>16&255,rgb>>8&255,rgb&255,rgb>>>24},0));
        }
    }

    static void compare(IndexColorModel a,IndexColorModel b) {
        System.out.println(a.equals(b)+" "+b.equals(a)+" "+(a.hashCode()==b.hashCode())
            +" "+a.equals(null)+" "+a.equals(a));
    }

    public static void main(String[] args) {
        for (int n : new int[]{1, 2, 3, 4, 5, 16, 17, 256}) {
            image(BufferedImage.TYPE_BYTE_BINARY, n, DataBuffer.TYPE_BYTE);
            image(BufferedImage.TYPE_BYTE_INDEXED, n, DataBuffer.TYPE_BYTE);
        }
        image(BufferedImage.TYPE_BYTE_INDEXED, 4, DataBuffer.TYPE_USHORT);
        image(BufferedImage.TYPE_INT_RGB, 4, DataBuffer.TYPE_BYTE);
        try { new BufferedImage(1, 1, BufferedImage.TYPE_BYTE_BINARY, null); }
        catch (NullPointerException e) { System.out.println("null palette"); }
        byte[] rgba={9,1,2,3,-1,0,-1,0,-1,30,31,32,0,-1,-1,-1,96};
        byte[] rgb={8,1,2,3,0,-1,0,30,31,32,-1,-1,-1};
        int[] argb={5,0xff010203,0xff00ff00,0x001e1f20,0x60ffffff};
        IndexColorModel a=new IndexColorModel(2,4,rgba,1,true);
        IndexColorModel b=new IndexColorModel(2,4,argb,1,true,-1,0);
        check(a);
        check(new IndexColorModel(3,4,rgb,1,false,1));
        check(new IndexColorModel(4,4,rgba,1,true,1));
        check(new IndexColorModel(5,4,argb,1,false,2,1));
        check(new IndexColorModel(12,4,argb,1,true,1,1));
        IndexColorModel sparse=new IndexColorModel(4,4,argb,1,0,BigInteger.valueOf(10));
        check(sparse);
        check(new IndexColorModel(4,4,argb,1,0,BigInteger.valueOf(31)));
        check(new IndexColorModel(9,4,argb,1,1,null));
        compare(a,b);
        compare(a,sparse);
        compare(sparse,new IndexColorModel(4,4,argb,1,0,BigInteger.valueOf(26)));
        compare(sparse,new IndexColorModel(4,4,argb,1,0,BigInteger.valueOf(14)));
        argb[1]=0;
        rgba[1]=0;
        compare(a,b);
        int[] gray=new int[19];
        Arrays.fill(gray,0xff666666);
        for(long mask:new long[]{-2,129,513,0}) {
            IndexColorModel m=new IndexColorModel(8,gray.length,gray,0,0,BigInteger.valueOf(mask));
            int[] entries=new int[gray.length];
            m.getRGBs(entries);
            System.out.println(m.getValidPixels()+" "+Arrays.toString(entries));
        }
        int[] large=new int[300];
        Arrays.fill(large,0xff222222);
        large[299]=0xffcc7700;
        IndexColorModel wide=new IndexColorModel(10,300,large,0,false,-1,1);
        System.out.println(wide.getRGB(new short[]{299})+" "+wide.getValidPixels().bitLength()+" "
            +Arrays.toString((short[])wide.getDataElements(0xffcc7700,null)));
        try { new IndexColorModel(2,4,argb,1,true,-1,2); } catch(IllegalArgumentException e) { System.out.println("type"); }
        try { new IndexColorModel(2,4,rgba,2,true); } catch(ArrayIndexOutOfBoundsException e) { System.out.println("size"); }
    }
}
