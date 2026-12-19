import java.awt.image.*;
import java.io.*;
import java.util.Arrays;
import java.nio.file.Files;
import javax.imageio.*;
import javax.imageio.stream.*;

public class ImageJpegBandsProbe {
    static final int[] R={0}, G={1}, B={2}, RGB={0,1,2}, BGR={2,1,0}, GB={1,2};
    static final int[][][] PAIRS = {
        {R,null}, {null,G}, {R,R}, {B,R}, {R,B}, {GB,{0,2}}, {RGB,BGR},
        {BGR,null}, {null,BGR}, {BGR,BGR}, {RGB,{1,2,3}}, {{3},R}, {R,{3}},
        {GB,R}, {{},{}}, {{1,2,0},RGB}
    };
    static BufferedImage image(int type, int argb) {
        BufferedImage i = new BufferedImage(12,10,type);
        for (int y=0; y<10; y++) for(int x=0; x<12; x++) i.setRGB(x,y,argb);
        return i;
    }
    static byte[] encode(int kind, int[] bands) throws Exception {
        return encode(kind, bands, -1);
    }
    static byte[] encode(int kind, int[] bands, int green) throws Exception {
        BufferedImage parent = new BufferedImage(17, 14, kind);
        BufferedImage src = parent.getSubimage(3, 2, 12, 10);
        for (int y=0; y<10; y++) for (int x=0; x<12; x++) src.setRGB(x,y,0x913880d0);
        if (green >= 0) {
            for (int y=0; y<10; y++) for (int x=0; x<12; x++)
                src.getRaster().setSample(x,y,1,green);
        }
        ImageWriter w=ImageIO.getImageWritersByFormatName("jpeg").next();
        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
        try(ImageOutputStream out=ImageIO.createImageOutputStream(bytes)){
            w.setOutput(out);
            ImageWriteParam p=w.getDefaultWriteParam();
            p.setSourceBands(bands);
            p.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
            p.setCompressionQuality(1f);
            w.write(null,new IIOImage(src,null,null),p);
        } finally {w.dispose();}
        return bytes.toByteArray();
    }
    static void show(BufferedImage i, int x, int y) {
        Raster r=i.getRaster();
        System.out.print(i.getType() + "/");
        for(int b=0;b<r.getNumBands();b++) System.out.print(r.getSample(x,y,b)+",");
    }
    static void read(byte[] data,int type,int[][] pair) throws Exception {
        ImageReader r=ImageIO.getImageReadersByFormatName("jpeg").next();
        try(ImageInputStream in=ImageIO.createImageInputStream(new ByteArrayInputStream(data))){
            r.setInput(in);
            ImageReadParam p=r.getDefaultReadParam();
            p.setSourceBands(pair[0]);
            p.setDestinationBands(pair[1]);
            p.setSourceSubsampling(2,2,0,0);
            p.setDestinationOffset(new java.awt.Point(1,1));
            BufferedImage dest=type==0?null:image(type,0x8327496b).getSubimage(1,2,7,6);
            if(dest!=null) p.setDestination(dest);
            BufferedImage result=r.read(0,p);
            if(dest!=null && dest!=result) throw new AssertionError();
            show(result,0,0);
            show(result,1,1);
            show(result,6,5);
            System.out.println();
        } finally {r.dispose();}
    }
    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        if (args.length != 0 && args[0].equals("two-band-diagnostic")) {
            String phase = "write";
            try {
                byte[] bytes = encode(BufferedImage.TYPE_INT_RGB, GB);
                phase = "read";
                BufferedImage result = ImageIO.read(new ByteArrayInputStream(bytes));
                System.out.println("JPEG two bands read " + (result != null));
            } catch (IOException | RuntimeException e) {
                System.out.println("JPEG two bands " + phase + " " + e.getClass().getName());
            }
            return;
        }
        for (int kind : new int[]{8,9}) {
            for (int g : new int[]{0,1,15,23,31}) {
                for (int[] bands : new int[][]{null, G, RGB, BGR, {1,0,2}, {1,2,0}, {2,0,1}, {0,2,1}}) {
                    System.out.print("packed " + kind + " " + g + " " + Arrays.toString(bands) + " ");
                    show(ImageIO.read(new ByteArrayInputStream(encode(kind, bands, g))), 0, 0);
                    System.out.println();
                }
            }
        }
        boolean check=args.length!=0 && args[0].equals("check");
        File gray=new File("gray.jpg");
        if(!check) {
            BufferedImage parent=image(10,0xff000000);
            BufferedImage view=parent.getSubimage(2,1,8,8);
            for(int y=0;y<8;y++) for(int x=0;x<8;x++) view.getRaster().setSample(x,y,0,73);
            if(!ImageIO.write(view,"JPG",gray)) throw new AssertionError();
        }
        BufferedImage decoded=ImageIO.read(gray);
        show(decoded,0,0);
        show(decoded,7,7);
        System.out.println();
        for(int kind=1;kind<=13;kind++){
            for(int[] bands:new int[][]{null,R,G,B,{3},RGB,BGR,{1,2,0},{0,1,2,3},{4},{}}) {
                // This 565 sample's green value (32) does not fit the red slot.
                // The reference encoder gives inconsistent output for this permutation.
                if(kind==BufferedImage.TYPE_USHORT_565_RGB && bands!=null && bands.length==3 && bands[0]==1) continue;
                System.out.print("write "+kind+" "+Arrays.toString(bands)+" ");
                String phase="encode";
                try {
                    byte[] data=encode(kind,bands);
                    phase="decode";
                    show(ImageIO.read(new ByteArrayInputStream(data)),0,0);
                    System.out.println();
                } catch(RuntimeException | IOException e){System.out.println(phase+" "+e.getClass().getName());}
            }
        }
        for(int source:new int[]{1,10}){
            File file=new File("source"+source+".jpg");
            if(!check) Files.write(file.toPath(),encode(source,null));
            byte[] data=Files.readAllBytes(file.toPath());
            if(source==BufferedImage.TYPE_BYTE_GRAY) {
                // No band selection. Preserve raw gray values in a translated
                // destination even with subsampling and a non-zero origin.
                System.out.print("gray to gray ");
                read(data, BufferedImage.TYPE_BYTE_GRAY, new int[][]{null, null});
            }
            for(int type=0;type<=13;type++){
                for(int[][] pair:PAIRS) {
                    System.out.print("read "+source+" "+type+" "+Arrays.toString(pair[0])+"/"+Arrays.toString(pair[1])+" ");
                    try{read(data,type,pair);}
                    catch(RuntimeException | IOException e){System.out.println(e.getClass().getName());}
                }
            }
        }
    }
}
