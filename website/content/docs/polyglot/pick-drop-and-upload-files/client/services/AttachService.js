@Service
export default class AttachService {
  /** @type {TacFiles} */
  @Needs
  files;

  _selected = '';
  name = '';
  digest = '';
  status = '';
  problem = '';

  choose() {
    this.files.pick('.pdf,image/*', false);
  }

  upload() {
    this.files.upload(this._selected, 'PUT', 'https://uploads.example.com/inbox', 'content-type: application/octet-stream');
  }

  /** @param {FilePicked} picked */
  @OnEvent
  picked(picked) {
    this.name = `${picked.name}, ${picked.size} bytes`;
    this.digest = picked.sha256;
    this._selected = picked.id;
  }

  /** @param {UploadFinished} finished */
  @OnEvent
  finished(finished) {
    this.status = `HTTP ${finished.status} ${finished.error}`;
  }
}
