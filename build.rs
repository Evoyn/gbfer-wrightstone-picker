fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("icon.ico");
        // Proper VERSIONINFO so the .exe reads as real software in Properties > Details.
        // Malware usually ships with blank or fake metadata, so this also lowers the odds
        // of a machine-learning false positive.
        res.set("ProductName", "GBFRER Transmarvel Wrightstone Picker");
        res.set("FileDescription", "GBFRER Transmarvel Wrightstone Picker");
        res.set("CompanyName", "Evoyn");
        res.set("LegalCopyright", "Evoyn");
        res.set("OriginalFilename", "GBFRER Wrightstone Picker.exe");
        res.set("InternalName", "GBFRER Wrightstone Picker");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed resources: {e}");
        }
    }
    println!("cargo:rerun-if-changed=icon.ico");
}
