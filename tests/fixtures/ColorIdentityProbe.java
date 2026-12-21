import java.awt.image.*;
import java.util.Arrays;

public class ColorIdentityProbe {
    static void identity(ColorModel m) {
        String text=m.toString();
        int begin=text.indexOf(" color space = ");
        int end=text.indexOf(" transparency = ");
        if (begin>=0) {
            System.out.println(text.substring(begin+15,end).equals(m.getColorSpace().toString()));
            text=text.substring(0,begin)+text.substring(end);
        }
        System.out.println(text);
        int hash=7;
        int[] props={m.getPixelSize(),Arrays.hashCode(m.getComponentSize()),m.getTransparency(),
            m.hasAlpha()?1:0,m.isAlphaPremultiplied()?1:0,m.getNumComponents(),
            m.getColorSpace().hashCode(),m.getTransferType()};
        for(int p:props) hash=89*hash+p;
        if (m instanceof PackedColorModel)
            hash=89*hash+Arrays.hashCode(((PackedColorModel)m).getMasks());
        if (m instanceof IndexColorModel) {
            IndexColorModel pal=(IndexColorModel)m;
            int[] table=new int[Math.max(256,Math.max(1<<m.getPixelSize(),pal.getMapSize()))];
            pal.getRGBs(table);
            hash=89*hash+Arrays.hashCode(table);
            hash=89*hash+pal.getMapSize();
            hash=89*hash+pal.getTransparentPixel();
        }
        System.out.println((m.hashCode()==hash)+" "+m.equals(null)+" "+m.equals("test"));
        for (int i=1;i<=13;i++) {
            ColorModel other=new BufferedImage(3,2,i).getColorModel();
            System.out.print(m.equals(other)?(m.hashCode()==other.hashCode()?"Y":"!"):"-");
        }
        System.out.println();
    }

    static void layout(IndexColorModel cm) {
        SampleModel sm=cm.createCompatibleSampleModel(3,2);
        WritableRaster r=cm.createCompatibleWritableRaster(3,2);
        System.out.println(sm.getDataType()+" "+sm.getSampleSize(0)+" "+cm.isCompatibleSampleModel(sm)+" "
            +r.getTransferType()+" "+r.getSampleModel().getSampleSize(0)+" "+cm.isCompatibleRaster(r));
    }

    public static void main(String[] args) {
        for(int i=1;i<=13;i++) identity(new BufferedImage(2,1,i).getColorModel());
        int[] palette={0xff010203,0x80000000,0x110088};
        IndexColorModel cm=new IndexColorModel(10,3,palette,0,true,-1,1);
        identity(cm);
        layout(cm);
        layout(new IndexColorModel(2,3,palette,0,false,1,0));
        layout(new IndexColorModel(4,3,palette,0,false,1,1));
        layout(new IndexColorModel(8,3,palette,0,false,-1,0));
    }
}
