> **Still worth sending; no reply is recorded.** On 2026-12-17 the owner decided to build the colour pack on the published terms without waiting (ADR 0016, addendum). The question below (or a follow-up that says what is now built: the CDS tiles at their own 512 pixels, WebP, a partial copy marked unclonable, non-commercial) should still go to the CDS. An earlier note here said it was sent on 2026-12-16.

# Draft: a question to the CDS (not sent)

To: cds-question@unistra.fr (the CDS helpdesk, as given on https://cds.unistra.fr/about/contact/, read 2026-12-16)

Subject: May resampled tiles of the DSS2 colour HiPS (P/DSS2/color) be bundled in a non-commercial open-source sky pack?

Hello,

We are building skyview, a small open-source (MIT) sky viewer component for amateur astronomy web pages (https://github.com/skyctl-space/skyview). We would like to show the DSS2 colour survey as the all-sky background. Your HiPS `P/DSS2/color` is marked `hips_status = public master clonableOnce`, `hips_license = ODbL-1.0`, `obs_copyright = Digitized Sky Survey - STScI/NASA, Colored & Healpixed by CDS`.

Could you tell us whether we may include tiles of it in a data pack that we publish (a GitHub release and a web demo), for non-commercial use, with the credit "Image: DSS2 colour, STScI/CDS (CDS HiPS), ODbL-1.0" and the STScI acknowledgement? The tiles would be derived: resampled to 64 x 64 pixels, re-encoded as lossy WebP, in our own file format (not a HiPS tree). If that is not allowed, we will keep fetching tiles live from alasky.cds.unistra.fr in the user's browser, with at most 6 requests in flight, one new request every 40 ms and a browser cache, and a switch to turn it off.

Thank you for the service,
(the owner's name)

---

# Draft 2: LDN and RCW (not sent; a courtesy, nothing waits for the answer)

To: cds-question@unistra.fr

Subject: Reuse terms of VizieR VII/7A (Lynds dark nebulae) and VII/216 (RCW), for a bundled data file

Hello,

skyview (https://github.com/skyctl-space/skyview, MIT code) bundles two small tables in a data pack that it publishes: Lynds' Catalogue of Dark Nebulae (VII/7A, Lynds 1962, ApJS 7, 1) and the H-alpha emission regions of Rodgers, Campbell and Whiteoak (VII/216, 1960, MNRAS 121, 103). We took the files from the CfA mirror of VizieR on 2026-12-18 (the CDS site was down), converted the positions from B1950 to J2000 and wrote them into our own binary format, with the papers and the VizieR catalogue numbers as the credit. The two ReadMes state no licence.

Could you tell us whether the data may be redistributed this way, including in a package that might one day be used commercially, and whether you want a different credit line?

Thank you for the service,
(the owner's name)
