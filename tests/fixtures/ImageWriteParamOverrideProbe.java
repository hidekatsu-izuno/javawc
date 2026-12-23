import javax.imageio.ImageWriteParam;

public class ImageWriteParamOverrideProbe extends ImageWriteParam {
    private int resets;

    ImageWriteParamOverrideProbe() {
        canWriteCompressed = true;
        compressionTypes = new String[] {"custom"};
    }

    @Override
    public void unsetCompression() {
        super.unsetCompression();
        resets++;
        compressionType = compressionTypes[0];
        compressionQuality = 0.25f;
    }

    public static void main(String[] args) {
        ImageWriteParamOverrideProbe p = new ImageWriteParamOverrideProbe();
        p.setCompressionMode(MODE_DEFAULT);
        System.out.println(p.resets);
        p.setCompressionMode(MODE_EXPLICIT);
        System.out.println(p.resets + " " + p.getCompressionType());
        p.setCompressionType("custom");
        p.setCompressionQuality(0.75f);
        p.setCompressionMode(MODE_EXPLICIT);
        System.out.println(p.resets + " " + p.getCompressionType() + " " + p.getCompressionQuality());
    }
}
