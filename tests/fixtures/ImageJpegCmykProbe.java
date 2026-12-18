import java.awt.Point;
import java.awt.image.BufferedImage;
import java.awt.image.Raster;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.ImageInputStream;

public class ImageJpegCmykProbe {
    static void put(ByteArrayOutputStream out, int... items) {
        for (int b : items) out.write(b);
    }

    // One 8x8 MCU, four constant planes. Quantizer 8 makes the DC values
    // exactly -64, -32, 32 and 64. No ICC profile or external image files.
    static byte[] fixture(int transform) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        put(out, 255,216);
        if (transform >= 0) put(out, 255,238,0,14,65,100,111,98,101,0,100,0,0,0,0,transform);
        put(out, 255,219,0,67,0);
        for (int i=0; i<64; i++) out.write(8);
        put(out, 255,192,0,20,8,0,8,0,8,4);
        for (int i=1; i<=4; i++) put(out,i,17,0);
        put(out, 255,196,0,39,0,0,2);
        for (int i=2; i<16; i++) out.write(0);
        put(out,6,7,16,1);
        for (int i=1; i<16; i++) out.write(0);
        put(out,0,255,218,0,14,4,1,0,2,0,3,0,4,0,0,63,0);
        String bits = "0101111110" + "000111110" + "001000000" + "0110000000" + "11";
        for (int i=0;i<bits.length();i+=8) out.write(Integer.parseInt(bits.substring(i,i+8),2));
        put(out,255,217);
        return out.toByteArray();
    }
    static void check(byte[] bytes, int type, int[] source, int[] target) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("jpeg").next();
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(bytes))) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceBands(source);
            p.setDestinationBands(target);
            p.setSourceSubsampling(2,2,0,0);
            p.setDestinationOffset(new Point(1,1));
            if (type != 0) {
                BufferedImage image = new BufferedImage(10,10,type);
                p.setDestination(image.getSubimage(2,2,6,6));
            }
            BufferedImage result = reader.read(0,p);
            Raster raster = result.getRaster();
            System.out.print(result.getType() + "/");
            for (int i=0; i<raster.getNumBands(); i++) System.out.print(raster.getSample(1,1,i) + ",");
            if (type == 0) {
                java.awt.image.ColorModel model = result.getColorModel();
                java.awt.color.ColorSpace space = model.getColorSpace();
                System.out.print(model.getNumColorComponents()+"/"+model.hasAlpha()+"/"+space.getType()+"/"+space.getNumComponents()+"/"+space.getName(3)+"/"+result.getRGB(1,1));
                result.setRGB(0,0,0xff129ae2);
                for (int i=0; i<4; i++) System.out.print("/"+raster.getSample(0,0,i));
            }
            System.out.println();
        } catch (RuntimeException | java.io.IOException e) {
            System.out.println(e.getClass().getName());
        } finally { reader.dispose(); }
    }
    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        int[] all={0,1,2,3}, reverse={3,2,1,0}, rgb={0,1,2}, k={3}, one={0};
        for (int transform : new int[]{0,2,-1}) {
            byte[] bytes = fixture(transform);
            BufferedImage direct = ImageIO.read(new ByteArrayInputStream(bytes));
            System.out.println("direct " + transform + " " + direct.getType() + " " + direct.getRGB(0,0));
            java.awt.image.ColorModel model = direct.getColorModel();
            Object raw = direct.getRaster().getDataElements(1,1,null);
            System.out.println("model " + model.getRGB(raw) + " " + model.getPixelSize()
                    + " " + model.getTransparency() + " " + Arrays.toString(model.getComponentSize()));
            for (int color : new int[]{0,0xffffffff,0xff129ae2,0x7f00ff00,0xff010101}) {
                byte[] data = (byte[]) model.getDataElements(color, null);
                System.out.println("pixel " + Arrays.toString(data) + " " + model.getRGB(data));
            }
            for (int type : new int[]{0,2,3,5,6,7,10}) {
                for (int[][] pair : new int[][][]{{null,null},{all,null},{reverse,all},{all,reverse},
                        {null,all},{rgb,rgb},{k,one},{{4},one},{{},{}},{k,all}}) {
                    System.out.print(transform+" "+type+" "+Arrays.toString(pair[0])+"/"+Arrays.toString(pair[1])+" ");
                    check(bytes,type,pair[0],pair[1]);
                }
            }
        }
    }
}
